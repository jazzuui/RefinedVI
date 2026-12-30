//! The mouse in menus: the menu item under the pointer gets the focus, as the pad's D-pad would
//! move it there (research and first version by Night6767, after the hover of another
//! community project; rewritten for truekeys).
//!
//! Where it runs:
//! - The UI system's message handler (`0x14583F9B0`, slot `+0x20` of the vtable at `0x14619E180`)
//!   is pointed at [`ui_message`], which only notes each UI system (`this`) it sees.
//! - The menus' per-frame input job (`0x140CAB350 (job)`, called at `0x140CAB155` and
//!   `0x1422B32D9`) is redirected through [`ui_frame`]: the hover walk runs there, on the UI's own
//!   thread, before the job.
//!
//! The walk: a UI system's screen stack (`+0x5C` depth, `+0x60` entries; entry `+0x2C` count,
//! `+0x30` focus wrappers `{object, u8 kind: 0 controller, 1 manager}`) -> each screen's focus tree
//! (controller: children `+0x60` / count `+0x68`, list flag `+0x1A8`; manager: `+0x58` / `+0x60`,
//! `+0x198`), node `+0x30 -> +0x10` its widget. Widgets: `+0x70` parent, `+0x148` flags (0x400
//! hidden), `+0x155` visible, `+0x16C` / `+0x170` children. The smallest focusable widget or list
//! row under the pointer gets the focus through the game's own setters. Every structure is read
//! through [`crate::peek`] (no faults); a game helper is only called on objects whose vtable lies
//! in the game image, and after the checks the first version needed (parent chains, the `+0x78`
//! lists `is_focusable` walks).
//!
//! The pointer: the Windows cursor when the host shows it over the game, else a pointer of the
//! plug-in's own that the mouse moves (the highlight shows where it is).

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};

use crate::pages::Page;
use crate::peek::{obj, ptr, r16, r32, r64, r8, rel as h_rel};
use crate::shop::Moment;

const UI_VTABLE_SLOT: usize = 0x0619_E1A0;
const UI_MESSAGE: usize = 0x0583_F9B0;
const UI_VTABLE: usize = 0x0619_E180;
const UI_FRAME: u32 = 0x00CA_B350;
const UI_FRAME_CALLS: [u32; 2] = [0x00CA_B155, 0x022B_32D9];
const GET_BOUNDS: usize = 0x0108_ABF0;
const IS_FOCUSABLE_CTRL: usize = 0x0232_F250;
const IS_FOCUSABLE_MGR: usize = 0x02A2_95F0;
const DYN_LIST: usize = 0x008E_84E0;
const LIST_ITEM_ID: usize = 0x02A2_BC50;
const CTRL_PROCESS_FOCUS: usize = 0x0232_E580;
const CTRL_SET_TARGET: usize = 0x0232_F300;
const MGR_PROCESS_FOCUS: usize = 0x02A2_8670;
const MGR_SET_TARGET: usize = 0x02A2_8820;
/// The highlight every selectable row has as a child (cards nest it 2 deep), and the phone's icons.
const ROW_HIGHLIGHT: usize = 0x061A_0F90;
const ICON_HIGHLIGHT: usize = 0x061A_7660;

const PROLOGUES: [(usize, [u8; 8]); 12] = [
    (UI_MESSAGE, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53]),
    (UI_FRAME as usize, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89]),
    (GET_BOUNDS, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x48]),
    (IS_FOCUSABLE_CTRL, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (IS_FOCUSABLE_MGR, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (DYN_LIST, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (LIST_ITEM_ID, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD6]),
    (CTRL_PROCESS_FOCUS, [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57]),
    (CTRL_SET_TARGET, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
    (MGR_PROCESS_FOCUS, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53]),
    (MGR_SET_TARGET, [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57]),
    (SET_SHOWN, [0x56, 0x48, 0x83, 0xEC, 0x20, 0x38, 0x91, 0x54]),
];

/// A menu has held still this long before the pointer moves its focus (screens being built).
const STEADY_MS: u64 = 120;
/// ... and has been open this long.
const MIN_OPEN_MS: u64 = 150;
/// After a wheel notch the hover waits until the pointer moves this far (share of the window).
const WHEEL_LOCK_MOVE: f32 = 0.012;
/// RefinedVI: ... and this far after a key: a hand on the desk moves the mouse a little.
const KEY_LOCK_MOVE: f32 = 0.004;

static BASE: AtomicUsize = AtomicUsize::new(0);
static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Set by the step: a menu is up (not the map), the plug-in is on, the game's window in front.
static MENU_ON: AtomicBool = AtomicBool::new(false);
/// The pointer (0..1 each way, f32 bits).
static PX: AtomicU32 = AtomicU32::new(0x3F00_0000);
static PY: AtomicU32 = AtomicU32::new(0x3F00_0000);
/// Out to the step: the pointer is over something focusable / the hover is working this menu.
static ON_ITEM: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
/// Something else moved the selection with the pointer here (f32 bits), and what it was: LOCK_*.
static LOCKED: AtomicU8 = AtomicU8::new(LOCK_NONE);
static LOCK_X: AtomicU32 = AtomicU32::new(0);
static LOCK_Y: AtomicU32 = AtomicU32::new(0);
const LOCK_NONE: u8 = 0;
/// A wheel notch.
const LOCK_PICKED: u8 = 1;
/// The list, to show the item under the pointer whole.
const LOCK_SHOWN: u8 = 2;
/// RefinedVI: a key.
const LOCK_KEY: u8 = 3;
/// The game's UI frames so far.
static FRAMES: AtomicU32 = AtomicU32::new(0);
/// RefinedVI, a click in a shop ([`look`]): it waits for an answer; where (x and y, f32 bits) and when it was made.
static LOOK: AtomicBool = AtomicBool::new(false);
static LOOK_PTR: AtomicU64 = AtomicU64::new(0);
static LOOK_ASKED: AtomicU64 = AtomicU64::new(0);
/// It found something, in this UI system (+ 1; 0: not yet).
static LOOK_IN: AtomicUsize = AtomicUsize::new(0);
/// The item that was asked for last, by the hover or a click: its list (0: it is no list's), where in there the marked
/// one is, and its id.
static ASKED_LIST: AtomicUsize = AtomicUsize::new(0);
static ASKED_CUR: AtomicUsize = AtomicUsize::new(0);
static ASKED_ID: AtomicU32 = AtomicU32::new(0);
/// The answer: 0 none yet, 1 nothing there, 2 an item.
static LOOKED: AtomicU8 = AtomicU8::new(0);
/// When a page last came up or was changed for another one (ms).
static PAGE_AT: AtomicU64 = AtomicU64::new(0);
/// A click on one that is not up for this long yet was meant for the page before.
const SEEN_MS: u64 = 350;
/// When a click last took something in a shop, and when the left button was last down there.
static TAKEN: Moment = Moment::new();
static LEFT_DOWN: Moment = Moment::new();
/// F11 asks for a dump of the focus trees (generation; taken by the next walk).
static DUMP_ASK: AtomicU32 = AtomicU32::new(0);
static DUMP_DONE: AtomicU32 = AtomicU32::new(0);
static DUMPS: AtomicU32 = AtomicU32::new(0);
/// The UI systems seen by the message handler (up to 16).
static SYSTEMS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
static FREE_SINCE: AtomicU64 = AtomicU64::new(0);
/// Per UI system: screens signature, since when (ms), the pointer last walked.
static SIG: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static SIG_SINCE: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static LAST_PTR: [AtomicU64; 16] = [const { AtomicU64::new(u64::MAX) }; 16];
/// RefinedVI ([`crate::pages`]): since when each UI system has screens (ms, 0: none), and when that was
/// last looked at with no menu up.
static SINCE: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
/// The UI system that time belongs to: a slot can get another one.
static SINCE_OF: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];
/// Its screens then ([`signature`]) and since when they are the same, and how its page was measured last
/// (the high half: whether it is shown; the low one: its area, f32 bits).
static HELD: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static HELD_SINCE: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static MEASURED: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];
static NOTED: AtomicU64 = AtomicU64::new(0);
/// Test builds: which slots hold a page that is shown (low 16 bits) and which of those are behind another.
#[cfg(feature = "look")]
pub static PAGES: AtomicU32 = AtomicU32::new(0);
/// Test builds: how many pages came up or changed (high 24 bits), and in which slot the last one.
#[cfg(feature = "look")]
pub static PAGE_NOTE: AtomicU32 = AtomicU32::new(0);
const NOTE_EVERY_MS: u64 = 50;
/// The list and item last asked for (not asked again).
static LAST_LIST: AtomicUsize = AtomicUsize::new(0);
static LAST_ITEM: AtomicU32 = AtomicU32::new(u32::MAX);
pub static WALKS: AtomicU64 = AtomicU64::new(0);
pub static FOCUS_MOVES: AtomicU64 = AtomicU64::new(0);

/// Whether the UI functions are the supported build's.
pub fn functions_match(base: usize, size: usize) -> bool {
    UI_VTABLE_SLOT + 8 <= size
        && PROLOGUES.iter().all(|&(rva, b)| {
            rva + b.len() <= size
                // SAFETY: inside the mapped image.
                && unsafe { core::slice::from_raw_parts((base + rva) as *const u8, b.len()) } == b
        })
        // SAFETY: as above.
        && unsafe { ((base + UI_VTABLE_SLOT) as *const usize).read_unaligned() } == base + UI_MESSAGE
}

pub fn sites() -> Vec<host::hooks::CallSite> {
    UI_FRAME_CALLS
        .iter()
        .map(|&call_rva| host::hooks::CallSite { call_rva, original_rva: UI_FRAME, replacement: ui_frame as *const core::ffi::c_void })
        .collect()
}

/// Points the UI system's message handler slot at [`ui_message`] (after the frame job's sites are in).
pub fn install_handler(base: usize) -> bool {
    BASE.store(base, Ordering::Release);
    let to = (ui_message as *const () as usize).to_le_bytes();
    // SAFETY: the vtable slot checked by functions_match; the old value is the stock handler.
    let ok = unsafe { host::hook::write(base + UI_VTABLE_SLOT, &to) };
    INSTALLED.store(ok, Ordering::Release);
    ok
}

pub fn installed() -> bool {
    INSTALLED.load(Ordering::Acquire)
}

/// The step's view: a menu is up, and where the pointer is.
pub fn set_pointer(on: bool, x: f32, y: f32) {
    let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
    PX.store(x.to_bits(), Ordering::Relaxed);
    PY.store(y.to_bits(), Ordering::Relaxed);
    if on && !MENU_ON.load(Ordering::Relaxed) {
        FREE_SINCE.store(host::sys::now_ms().max(1), Ordering::Relaxed);
        PAUSE_FRAMES.store(0, Ordering::Relaxed);
        // The focus moves only once the pointer moves (not to wherever it rests as the menu
        // opens); until a walk finds it over empty space, a click picks the selected item.
        let key = (u64::from(x.to_bits()) << 32) | u64::from(y.to_bits());
        for p in &LAST_PTR {
            p.store(key, Ordering::Relaxed);
        }
        ON_ITEM.store(true, Ordering::Relaxed);
    }
    MENU_ON.store(on, Ordering::Release);
    if !on {
        ON_ITEM.store(false, Ordering::Relaxed);
        ACTIVE.store(false, Ordering::Relaxed);
        LOCKED.store(LOCK_NONE, Ordering::Relaxed);
        LOOK.store(false, Ordering::Relaxed);
        ON_CONTROL.store(false, Ordering::Relaxed);
        DRAG.store(DRAG_NONE, Ordering::Relaxed);
        LR_STEPS.store(0, Ordering::Relaxed);
    }
}

/// RefinedVI: a shop's page is open, and whether the list on it runs across the screen (a rack of clothes: the
/// wheel goes to the sides there) or down it.
static SHOP: AtomicBool = AtomicBool::new(false);
static ACROSS: AtomicBool = AtomicBool::new(false);
static ACROSS_AT: AtomicU64 = AtomicU64::new(0);
/// The page has no list and shows one thing at a time ([`one_by_one`]).
static ONE: AtomicBool = AtomicBool::new(false);
const ACROSS_EVERY_MS: u64 = 100;

pub fn set_shop(open: bool) {
    if !SHOP.swap(open, Ordering::Relaxed) && open {
        ACROSS_AT.store(0, Ordering::Relaxed);
        ONE.store(false, Ordering::Relaxed);
    }
}

pub fn list_across() -> bool {
    ACROSS.load(Ordering::Relaxed)
}

pub fn shows_one() -> bool {
    ONE.load(Ordering::Relaxed)
}

/// A click on a shop's page at this point (0..1), now: what is there, whether the pointer moved or not? The item gets
/// the focus; [`looked`] says yes once the game has it marked.
pub fn look(x: f32, y: f32, now: u64) {
    LOOK_PTR.store((u64::from(x.to_bits()) << 32) | u64::from(y.to_bits()), Ordering::Relaxed);
    LOOK_ASKED.store(now, Ordering::Relaxed);
    LOOK_IN.store(0, Ordering::Relaxed);
    LOOKED.store(0, Ordering::Relaxed);
    LOOK.store(true, Ordering::Release);
}

/// The click waits no longer.
pub fn look_off() {
    LOOK.store(false, Ordering::Relaxed);
}

/// The answer, once: whether the click is on an item.
pub fn looked() -> Option<bool> {
    match LOOKED.swap(0, Ordering::AcqRel) {
        0 => None,
        answer => Some(answer == 2),
    }
}

/// The click has taken it: the next one waits a little.
pub fn click_taken(now: u64) {
    TAKEN.set(now, FRAMES.load(Ordering::Relaxed));
}

/// The left button is down on a shop's page.
pub fn hold(now: u64) {
    LEFT_DOWN.set(now, FRAMES.load(Ordering::Relaxed));
}

/// It is, or was a moment ago: neither the pointer nor the wheel marks anything else meanwhile.
pub fn holds(now: u64) -> bool {
    SHOP.load(Ordering::Relaxed) && !LEFT_DOWN.over(&crate::shop::AFTER, now, FRAMES.load(Ordering::Relaxed))
}

/// The hover keeps off until the pointer moves away from here. Then the item it asked for last counts as any other:
/// the selection has left it.
fn lock(why: u8) {
    LAST_ITEM.store(u32::MAX, Ordering::Relaxed);
    LOCK_X.store(PX.load(Ordering::Relaxed), Ordering::Relaxed);
    LOCK_Y.store(PY.load(Ordering::Relaxed), Ordering::Relaxed);
    LOCKED.store(why, Ordering::Release);
}

/// A key went down, which may have moved the selection.
pub fn key_used() {
    lock(LOCK_KEY);
}

/// Another page came up. What the wheel picked in a shop was on the one before.
fn page_changed(now: u64, _system: usize) {
    PAGE_AT.store(now, Ordering::Relaxed);
    #[cfg(feature = "look")]
    PAGE_NOTE.store((PAGE_NOTE.load(Ordering::Relaxed) & !0xFF).wrapping_add(0x100) | _system as u32, Ordering::Relaxed);
    if SHOP.load(Ordering::Relaxed) {
        LOCKED.store(LOCK_NONE, Ordering::Relaxed);
    }
}

/// How the rows of the first list in `w` lie. None: there is no list with two rows to see.
fn runs_across(base: usize, w: usize, depth: usize) -> Option<bool> {
    let (count, arr) = (r32(w + 0x16C) as usize, r64(w + 0x170));
    if depth > 5 || !(1..=512).contains(&count) || !ptr(arr) {
        return None;
    }
    let shown = || (0..count).map(|i| r64(arr + 8 * i)).filter(|&c| visible(base, c));
    let mut rows = shown().filter(|&c| has_highlight(base, c, 0)).filter_map(|c| bounds(base, c));
    if let (Some(a), Some(b)) = (rows.next(), rows.next()) {
        return Some((b[0] - a[0]).abs() > (b[1] - a[1]).abs());
    }
    shown().find_map(|c| runs_across(base, c, depth + 1))
}

/// A shop's page that shows one thing at a time and has no list to point at ("1 / 9", ammunition): beside the number
/// are the keys that go to the next one.
const PROMPT: usize = 0x0619_D8F0;
const ONE_BY_ONE: u32 = 0xBA37_362F;

fn one_by_one(base: usize, entries: &[(usize, usize)]) -> bool {
    fn within(base: usize, w: usize, depth: usize) -> bool {
        visible(base, w) && ((r64(w) == base + PROMPT && r32(w + 0x134) == ONE_BY_ONE)
            || (depth < 14 && children(base, w).into_iter().any(|c| within(base, c, depth + 1))))
    }
    // From the top: the focus is on an empty part of the page there.
    focus_roots(base, entries).into_iter().any(|w| within(base, top_root(w), 0))
}

/// The step's view of the left button while a menu is up (Settings arrows, sliders, scrollbar).
pub fn set_button(down: bool) {
    BUTTON.store(down, Ordering::Relaxed);
}

/// The left button belongs to a Settings control (`<` / `>`, a slider bar, the scrollbar) rather
/// than to accept: the step keeps it from pressing Enter.
pub fn on_control() -> bool {
    installed() && (ON_CONTROL.load(Ordering::Relaxed) || DRAG.load(Ordering::Relaxed) != DRAG_NONE)
}

/// Left / right steps the Settings controls asked for (negative: left). The step presses the native
/// Left / Right keys for them, one at a time.
pub fn take_lr() -> i32 {
    LR_STEPS.swap(0, Ordering::Relaxed)
}

/// A click in the menu should go through: the hover isn't working this menu, or the pointer is
/// over something it can focus.
pub fn click_allowed() -> bool {
    !installed() || !ACTIVE.load(Ordering::Relaxed) || ON_ITEM.load(Ordering::Relaxed)
}

/// The wheel moved the selection: the hover keeps off until the pointer moves away from here.
pub fn wheel_moved() {
    // The selection was picked on purpose: a click takes it wherever the pointer is.
    ON_ITEM.store(true, Ordering::Relaxed);
    lock(LOCK_PICKED);
}

pub fn ask_dump() {
    DUMP_ASK.fetch_add(1, Ordering::Relaxed);
}

/// Dumps written so far (the step logs new ones).
pub fn dumps() -> u32 {
    DUMPS.load(Ordering::Relaxed)
}

unsafe extern "system" fn ui_message(this: usize, a: usize, b: usize, c: usize) -> usize {
    let base = BASE.load(Ordering::Acquire);
    if ptr(this) && r64(this) == base + UI_VTABLE && !SYSTEMS.iter().any(|s| s.load(Ordering::Relaxed) == this) {
        if let Some(free) = SYSTEMS.iter().find(|s| s.load(Ordering::Relaxed) == 0) {
            let _ = free.compare_exchange(0, this, Ordering::AcqRel, Ordering::Relaxed);
        } else {
            // Full: the oldest goes (gone ones are dropped by the walk).
            SYSTEMS[0].store(this, Ordering::Relaxed);
        }
    }
    let f: unsafe extern "system" fn(usize, usize, usize, usize) -> usize = core::mem::transmute(base + UI_MESSAGE);
    f(this, a, b, c)
}

unsafe extern "system" fn ui_frame(job: usize) {
    let base = BASE.load(Ordering::Acquire);
    if installed() && !BUSY.swap(true, Ordering::Acquire) {
        frame(base);
        BUSY.store(false, Ordering::Release);
    }
    let f: unsafe extern "system" fn(usize) = core::mem::transmute(base + UI_FRAME as usize);
    f(job);
}

/// A UI system's screen stack, top first: (screen count, focus wrappers).
fn stack(ui: usize) -> Vec<(usize, usize)> {
    let depth = r32(ui + 0x5C) as usize;
    let at = r64(ui + 0x60);
    let mut out = Vec::new();
    if depth == 0 || depth > 64 || !ptr(at) {
        return out;
    }
    for k in (0..depth).rev() {
        let e = r64(at + 8 * k);
        if !ptr(e) {
            continue;
        }
        let (n, screens) = (r32(e + 0x2C) as usize, r64(e + 0x30));
        if (1..=64).contains(&n) && ptr(screens) {
            out.push((n, screens));
        }
    }
    out
}

/// What the screens of a UI system are: another number once one comes, goes or is made anew.
fn signature(entries: &[(usize, usize)]) -> u64 {
    entries.iter().fold(0u64, |a, &(c, sc)| {
        let first = if ptr(sc) { r64(sc) } else { 0 };
        let o = if ptr(first) { r64(first) } else { 0 };
        a.rotate_left(7) ^ (c as u64) ^ (sc as u64).rotate_left(17) ^ (first as u64).rotate_left(29) ^ (o as u64).rotate_left(41)
    })
}

/// Whether the screens of the UI system at `i` have been the same for [`STEADY_MS`], as [`note_pages`] saw
/// them: the game's bounds function isn't called on widgets that are still being made.
fn steady(i: usize, now: u64) -> bool {
    now.saturating_sub(HELD_SINCE[i].load(Ordering::Relaxed)) >= STEADY_MS
}

/// Notes since when each UI system has screens. `look`: a menu is up, so what they show is measured too,
/// once a page has held still; until then it counts as it was measured last.
fn note_pages(base: usize, now: u64, look: bool) -> [Page; 16] {
    let mut pages = [Page::default(); 16];
    for (i, slot) in SYSTEMS.iter().enumerate() {
        let ui = slot.load(Ordering::Relaxed);
        let entries = if ptr(ui) && r64(ui) == base + UI_VTABLE { stack(ui) } else { Vec::new() };
        if entries.is_empty() {
            SINCE[i].store(0, Ordering::Relaxed);
            continue;
        }
        if SINCE_OF[i].swap(ui, Ordering::Relaxed) != ui || SINCE[i].load(Ordering::Relaxed) == 0 {
            SINCE[i].store(now.max(1), Ordering::Relaxed);
            HELD_SINCE[i].store(now, Ordering::Relaxed);
            MEASURED[i].store(0, Ordering::Relaxed);
            page_changed(now, i);
        }
        let screens = signature(&entries);
        if HELD[i].swap(screens, Ordering::Relaxed) != screens {
            HELD_SINCE[i].store(now, Ordering::Relaxed);
            page_changed(now, i);
        }
        pages[i].since = SINCE[i].load(Ordering::Relaxed);
        if !look || !steady(i, now) {
            let last = MEASURED[i].load(Ordering::Relaxed);
            pages[i].live = last >> 32 != 0;
            pages[i].area = f32::from_bits(last as u32);
            continue;
        }
        for &(n, screens) in &entries {
            for s in 0..n {
                let wrapper = r64(screens + 8 * s);
                let o = if ptr(wrapper) && r8(wrapper + 8) <= 1 { r64(wrapper) } else { 0 };
                if !obj(base, o) || !focus_active(o) {
                    continue;
                }
                let Some(w) = widget_of(r64(o + 0x30)).filter(|&w| visible(base, w)) else { continue };
                if let Some([_, _, wide, high]) = bounds(base, top_root(w)) {
                    pages[i].live = true;
                    pages[i].area = pages[i].area.max(wide * high);
                }
            }
        }
        MEASURED[i].store((u64::from(pages[i].live) << 32) | u64::from(pages[i].area.to_bits()), Ordering::Relaxed);
    }
    pages
}

fn frame(base: usize) {
    FRAMES.fetch_add(1, Ordering::Relaxed);
    let ask = DUMP_ASK.load(Ordering::Relaxed);
    let dump = ask != DUMP_DONE.load(Ordering::Relaxed);
    let tab = TAB_ASK.swap(NO_TAB, Ordering::AcqRel);
    let row = ROW_ASK.swap(NO_TAB, Ordering::AcqRel);
    let now = host::sys::now_ms();
    // Before the page is drawn for the first time, and before the step knows of it.
    if pause_signs(base) != 0 || MENU_ON.load(Ordering::Acquire) {
        pause_rows(base);
    }
    if !MENU_ON.load(Ordering::Acquire) && !dump && tab == NO_TAB && row == NO_TAB {
        if now.saturating_sub(NOTED.load(Ordering::Relaxed)) >= NOTE_EVERY_MS {
            NOTED.store(now, Ordering::Relaxed);
            note_pages(base, now, false);
        }
        return;
    }
    let pages = note_pages(base, now, true);
    #[cfg(feature = "look")]
    PAGES.store(
        (0..16).filter(|&i| pages[i].live).fold(0, |bits, i| {
            bits | (1 << i) | (u32::from(crate::pages::behind(&pages, i)) << (16 + i))
        }),
        Ordering::Relaxed,
    );
    let mut look = LOOK.load(Ordering::Acquire);
    let asked = LOOK_ASKED.load(Ordering::Relaxed);
    if look && (TAKEN.double(asked) || PAGE_AT.load(Ordering::Relaxed) + SEEN_MS > asked) {
        LOOK.store(false, Ordering::Relaxed);
        LOOKED.store(1, Ordering::Release);
        look = false;
    }
    look &= TAKEN.over(&crate::shop::APART, now, FRAMES.load(Ordering::Relaxed));
    let (px, py) = if look {
        let at = LOOK_PTR.load(Ordering::Relaxed);
        (f32::from_bits((at >> 32) as u32), f32::from_bits(at as u32))
    } else {
        (f32::from_bits(PX.load(Ordering::Relaxed)), f32::from_bits(PY.load(Ordering::Relaxed)))
    };
    let mut any = false;
    let mut settings = false;
    let mut tab_waits = false;
    let (mut item, mut shown, mut wait) = (false, false, false);
    for (i, slot) in SYSTEMS.iter().enumerate() {
        let ui = slot.load(Ordering::Relaxed);
        if ui == 0 {
            continue;
        }
        if !ptr(ui) || r64(ui) != base + UI_VTABLE {
            slot.store(0, Ordering::Relaxed);
            continue;
        }
        let entries = stack(ui);
        if entries.is_empty() {
            continue;
        }
        if dump {
            write_dump(base, ui, &entries, px, py);
        }
        // A page behind another takes neither the pointer nor a click.
        if crate::pages::behind(&pages, i) {
            continue;
        }
        if tab != NO_TAB {
            if steady(i, now) {
                tab_clicked(base, &entries, f32::from_bits((tab >> 32) as u32), f32::from_bits(tab as u32));
            } else {
                tab_waits = true;
            }
        }
        if row != NO_TAB {
            let nx = f32::from_bits((row >> 32) as u32);
            if steady(i, now) {
                map_list_clicked(base, &entries, nx, f32::from_bits(row as u32));
            } else if nx < crate::tabs::EDGE_LIST {
                // The second click of two, while the first opens the row: not one on the map behind the list.
                ROW_HIT.store(true, Ordering::Release);
            }
        }
        if MENU_ON.load(Ordering::Relaxed) {
            if SHOP.load(Ordering::Relaxed) && steady(i, now) && now.saturating_sub(ACROSS_AT.load(Ordering::Relaxed)) >= ACROSS_EVERY_MS {
                ACROSS_AT.store(now, Ordering::Relaxed);
                if let Some(across) = focus_roots(base, &entries).into_iter().find_map(|w| runs_across(base, w, 0)) {
                    ACROSS.store(across, Ordering::Relaxed);
                    ONE.store(false, Ordering::Relaxed);
                } else if one_by_one(base, &entries) {
                    ACROSS.store(true, Ordering::Relaxed);
                    ONE.store(true, Ordering::Relaxed);
                }
            }
            let under = walk(base, i, &entries, now, px, py, look);
            any |= under != Under::Unready;
            item |= under == Under::Item;
            wait |= matches!(under, Under::Unready | Under::Soon);
            // Nothing to point at: the click takes what the page shows.
            shown |= look && under == Under::Nothing && one_by_one(base, &entries);
            settings |= settings_controls(base, &entries, now, px, py);
        }
    }
    // Clicked while a page was still being made, and on no tab of another one: again in the next frame,
    // unless there is a newer click.
    if tab_waits && !on_tab() && now.saturating_sub(TAB_ASKED.load(Ordering::Relaxed)) < TAB_WAIT_MS {
        let _ = TAB_ASK.compare_exchange(NO_TAB, tab, Ordering::AcqRel, Ordering::Relaxed);
    }
    if dump {
        DUMP_DONE.store(ask, Ordering::Relaxed);
        #[cfg(feature = "look")]
        look::write(base);
    }
    if look && any && (item || !wait) {
        LOOK.store(false, Ordering::Relaxed);
        LOOKED.store(if (item || shown) && !on_tab() { 2 } else { 1 }, Ordering::Release);
    }
    if !settings {
        ON_CONTROL.store(false, Ordering::Relaxed);
        DRAG.store(DRAG_NONE, Ordering::Relaxed);
    }
    PREV_BUTTON.store(BUTTON.load(Ordering::Relaxed), Ordering::Relaxed);
    ACTIVE.store(any, Ordering::Relaxed);
}

// --- RefinedVI: rows left out of the pause menu ------------------------------------------------

/// A widget's id, its own mark (1: it shows whenever what it is in does), and the game's function that changes the
/// mark. The list closes up then and the selection skips the row. No row is taken out of the list: VISE counts them.
const ID: usize = 0x134;
const OWN_MARK: usize = 0x154;
const SET_SHOWN: usize = 0x00B8_44A0;
/// The ids from the root of the pause menu's tree down to its list, and those of the rows Store and Help.
const PAUSE_LIST: [u32; 10] = [
    0x770F_1A11, 0x2CAE_0838, 0x0EFA_3D24, 0x8C61_D597, 0xBB74_F894, 0xDE87_BB8C, 0x6316_6C4B, 0xB0E3_0C26, 0x0632_3067, 0x2482_E34C,
];
const PAUSE_ROWS: [u32; 2] = [0x7C26_D96C, 0x9AF1_9D91];
/// Which of the two the player wants there, one bit each, and the widgets that were hidden here.
static ROWS_WANTED: AtomicU8 = AtomicU8::new(0b11);
static ROWS_HID: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Frames since the menu came up, and for the log: (changes so far << 16) | that number at the last one.
static PAUSE_FRAMES: AtomicU32 = AtomicU32::new(0);
static ROWS_NOTE: AtomicU32 = AtomicU32::new(0);

pub fn set_pause_rows(store: bool, help: bool) {
    ROWS_WANTED.store(u8::from(store) | (u8::from(help) << 1), Ordering::Relaxed);
}

/// Another number after every change, and the frame of the menu it came in.
pub fn pause_rows_note() -> (u32, u32) {
    let n = ROWS_NOTE.load(Ordering::Relaxed);
    (n >> 16, n & 0xFFFF)
}

/// The widget at the end of `ids`, `top` being the first of them.
fn follow(base: usize, top: usize, ids: &[u32]) -> Option<usize> {
    let (&first, rest) = ids.split_first()?;
    if r32(top + ID) != first {
        return None;
    }
    rest.iter().try_fold(top, |w, &id| children(base, w).into_iter().find(|&c| r32(c + ID) == id))
}

fn pause_rows(base: usize) {
    let frames = PAUSE_FRAMES.fetch_add(1, Ordering::Relaxed);
    let wanted = ROWS_WANTED.load(Ordering::Relaxed);
    if wanted == 0b11 && ROWS_HID.iter().all(|w| w.load(Ordering::Relaxed) == 0) {
        return;
    }
    for slot in &SYSTEMS {
        let ui = slot.load(Ordering::Relaxed);
        if !ptr(ui) || r64(ui) != base + UI_VTABLE {
            continue;
        }
        let Some(list) = tops(base, &stack(ui)).into_iter().find_map(|top| follow(base, top, &PAUSE_LIST)) else { continue };
        for row in children(base, list) {
            let Some(i) = PAUSE_ROWS.iter().position(|&id| id == r32(row + ID)) else { continue };
            let (want, shows) = (wanted >> i & 1 != 0, r8(row + OWN_MARK) != 0);
            // One the game itself has hidden stays hidden.
            if want == shows || (want && ROWS_HID[i].load(Ordering::Relaxed) != row) {
                continue;
            }
            // SAFETY: the game's own function (its first bytes were compared), on the UI's thread, for a widget of the list
            // it shows now.
            unsafe {
                let set: unsafe extern "system" fn(usize, u8) = core::mem::transmute(base + SET_SHOWN);
                set(row, u8::from(want));
            }
            ROWS_HID[i].store(if want { 0 } else { row }, Ordering::Relaxed);
            let n = (ROWS_NOTE.load(Ordering::Relaxed) >> 16).wrapping_add(1);
            ROWS_NOTE.store((n << 16) | frames.min(0xFFFF), Ordering::Relaxed);
        }
    }
}

/// The widgets of the screens that have the focus, those on top first.
fn focus_roots(base: usize, entries: &[(usize, usize)]) -> Vec<usize> {
    let mut out = Vec::new();
    for &(n, screens) in entries {
        for s in 0..n {
            let wrapper = r64(screens + 8 * s);
            let o = if ptr(wrapper) && r8(wrapper + 8) <= 1 { r64(wrapper) } else { 0 };
            if obj(base, o) && focus_active(o) {
                out.extend(widget_of(r64(o + 0x30)).filter(|&w| visible(base, w)));
            }
        }
    }
    out
}

fn widget_of(holder: usize) -> Option<usize> {
    if !ptr(holder) {
        return None;
    }
    let w = r64(holder + 0x10);
    ptr(w).then_some(w)
}

fn visible(base: usize, w: usize) -> bool {
    obj(base, w) && r32(w + 0x148) & 0x400 == 0 && r8(w + 0x155) == 1
}

const SYSTEM_PAUSE: usize = 0x0744_6278;

pub fn system_paused(base: usize) -> bool {
    r8(base + SYSTEM_PAUSE) == 1
}

/// The game's other signs of a menu, as VODKA's mouselook.rs names them: the front end is up, the player has
/// paused, a menu has.
const FRONTEND_UP: usize = 0x0984_8C01;
const USER_PAUSE: usize = 0x0ABB_E2E0;
const MENU_PAUSE: usize = 0x0ABB_E2E1;

/// Which of those are set, one bit each: front end, player, menu, system.
pub fn pause_signs(base: usize) -> u8 {
    [FRONTEND_UP, USER_PAUSE, MENU_PAUSE, SYSTEM_PAUSE]
        .iter()
        .enumerate()
        .fold(0, |bits, (i, &at)| bits | (u8::from(r8(base + at) != 0) << i))
}

// Food, drinks and workout weights share a picker. Its list flags and the
// number of rows are item data and can change as new items come into view.
pub fn item_picker_open(base: usize) -> bool {
    for system in &SYSTEMS {
        let ui = system.load(Ordering::Acquire);
        if !ptr(ui) || r64(ui) != base + UI_VTABLE {
            continue;
        }
        let entries = stack(ui);
        let [(1, screens)] = entries.as_slice() else { continue };
        let wrapper = r64(*screens);
        if !ptr(wrapper) || r8(wrapper + 8) != 0 {
            continue;
        }
        let node = r64(wrapper);
        let (_, count_at, list_at, _) = layout(false);
        if !obj(base, node) || r64(node) != base + 0x061B_9F10 || !focus_active(node)
            || r16(node + count_at) != 0 || r32(node + list_at) == 0
        {
            continue;
        }
        let Some(root) = widget_of(r64(node + 0x30)) else { continue };
        if !picker_widget_visible(base, root) || r64(root) != base + 0x0631_1FE0 || r32(root + 0x16C) != 1 {
            continue;
        }
        let children = r64(root + 0x170);
        let list = if ptr(children) { r64(children) } else { 0 };
        if picker_widget_visible(base, list) && r64(list) == base + 0x0631_B060 {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AtmScreen {
    Operation,
    Amount,
}

/// Identifies the ATM screen from its layout and controls.
pub fn atm_screen(base: usize) -> Option<AtmScreen> {
    for system in &SYSTEMS {
        let ui = system.load(Ordering::Acquire);
        if !ptr(ui) || r64(ui) != base + UI_VTABLE {
            continue;
        }
        let entries = stack(ui);
        let Some((1, screens)) = entries.first() else { continue };
        let wrapper = r64(*screens);
        if !ptr(wrapper) || r8(wrapper + 8) != 0 {
            continue;
        }
        let node = r64(wrapper);
        if !obj(base, node) || r64(node) != base + 0x061B_9F10 {
            continue;
        }
        let Some(root) = widget_of(r64(node + 0x30)) else { continue };
        if !obj(base, root) || r64(root) != base + 0x0631_00A0 || r32(root + 0x16C) != 6 {
            continue;
        }
        let children = r64(root + 0x170);
        if !ptr(children) {
            continue;
        }
        let operation = r64(children + 16);
        let panel = r64(children + 24);
        if !obj(base, operation) || !obj(base, panel) || r64(panel) != base + 0x0631_0470 {
            continue;
        }
        match r64(operation).checked_sub(base) {
            Some(0x0631_0470) if (2..6).all(|i| {
                let button = r64(children + 8 * i);
                obj(base, button) && r64(button) == base + 0x0631_0470
            }) => return Some(AtmScreen::Operation),
            Some(0x0631_AD00) if r32(panel + 0x16C) == 2 => {
                let panel_children = r64(panel + 0x170);
                if !ptr(panel_children) { continue; }
                let amount_panel = r64(panel_children + 8);
                if !obj(base, amount_panel) || r64(amount_panel) != base + 0x0631_00A0
                    || r32(amount_panel + 0x16C) != 7
                {
                    continue;
                }
                let controls = r64(amount_panel + 0x170);
                if ptr(controls) && [3, 6].into_iter().all(|i| {
                    let arrow = r64(controls + 8 * i);
                    obj(base, arrow) && r64(arrow) == base + 0x0619_DBA0
                }) {
                    return Some(AtmScreen::Amount);
                }
            }
            _ => {}
        }
    }
    None
}

fn picker_widget_visible(base: usize, widget: usize) -> bool {
    obj(base, widget) && crate::picker::widget_visible(r32(widget + 0x148), r8(widget + 0x155))
}

fn focus_active(node: usize) -> bool {
    ptr(node) && {
        let p = r64(node + 0x48);
        ptr(p) && r8(p + 0x20) != 0
    }
}

fn top_root(mut w: usize) -> usize {
    for _ in 0..16 {
        let parent = r64(w + 0x70);
        if !ptr(parent) || parent == w {
            break;
        }
        w = parent;
    }
    w
}

/// Whether the game's bounds function may be called on `w`: it calls each parent's vtable `+0x18`
/// up the `+0x70` chain, so every parent must be an object of the image.
fn bounds_safe(base: usize, w: usize) -> bool {
    if !obj(base, w) {
        return false;
    }
    let mut p = r64(w + 0x70);
    for _ in 0..32 {
        if p == 0 {
            return true;
        }
        if !obj(base, p) {
            return false;
        }
        let next = r64(p + 0x70);
        if next == p {
            return true;
        }
        p = next;
    }
    false
}

#[repr(C, align(16))]
struct Rect([f32; 4]);

fn bounds(base: usize, w: usize) -> Option<[f32; 4]> {
    if !bounds_safe(base, w) {
        return None;
    }
    let mut r = Rect([0.0; 4]);
    // SAFETY: the game's bounds function (prologue checked) on a widget whose chain was checked.
    unsafe {
        let f: unsafe extern "system" fn(usize, *mut Rect) = core::mem::transmute(base + GET_BOUNDS);
        f(w, &mut r);
    }
    (r.0.iter().all(|v| v.is_finite()) && r.0[2] > 1e-4 && r.0[3] > 1e-4).then_some(r.0)
}

fn contains(r: [f32; 4], px: f32, py: f32) -> Option<f32> {
    let [x, y, w, h] = r;
    const EPS: f32 = 0.001;
    (px >= x - EPS && px <= x + w + EPS && py >= y - EPS && py <= y + h + EPS).then_some(w * h)
}

/// `r` entirely inside `clip` (1 px slack; no clip: yes). A row only partly in its list's view made
/// the game scroll under a still pointer.
fn inside(r: [f32; 4], clip: Option<[f32; 4]>) -> bool {
    let Some([cx, cy, cw, ch]) = clip else { return true };
    let [x, y, w, h] = r;
    x >= cx - 1.0 && y >= cy - 1.0 && x + w <= cx + cw + 1.0 && y + h <= cy + ch + 1.0
}

/// Hoverable inside `clip`: wholly inside, or (big cards of a carousel or grid) at least 40% visible
/// with the pointer inside the clip.
fn visible_in_clip(r: [f32; 4], clip: Option<[f32; 4]>, px: f32, py: f32) -> bool {
    if inside(r, clip) {
        return true;
    }
    let Some(c) = clip else { return true };
    if contains(c, px, py).is_none() {
        return false;
    }
    let [x, y, w, h] = r;
    if w < 300.0 || h < 300.0 {
        return false;
    }
    let ox = (x + w).min(c[0] + c[2]) - x.max(c[0]);
    let oy = (y + h).min(c[1] + c[3]) - y.max(c[1]);
    ox > 0.0 && oy > 0.0 && ox * oy >= 0.40 * (w * h)
}

fn has_highlight(base: usize, w: usize, depth: usize) -> bool {
    let count = r32(w + 0x16C) as usize;
    let arr = r64(w + 0x170);
    if count == 0 || count > 64 || !ptr(arr) {
        return false;
    }
    (0..count).any(|i| {
        let c = r64(arr + 8 * i);
        if !ptr(c) {
            return false;
        }
        let vt = r64(c);
        vt == base + ROW_HIGHLIGHT || (depth == 0 && vt == base + ICON_HIGHLIGHT) || (depth < 2 && has_highlight(base, c, depth + 1))
    })
}

fn dyn_list(base: usize, w: usize) -> bool {
    // SAFETY: the game's helper (prologue checked) on a visible widget of the image.
    unsafe { core::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + DYN_LIST)(w) != 0 }
}

fn item_id(base: usize, list: usize, i: i32) -> i32 {
    // SAFETY: as dyn_list.
    unsafe { core::mem::transmute::<usize, unsafe extern "system" fn(usize, i32) -> i32>(base + LIST_ITEM_ID)(list, i) }
}

/// The list row under the point (the game's item id, area, partly clipped), nested lists included.
fn list_item(base: usize, w: usize, px: f32, py: f32, depth: usize, clip: Option<[f32; 4]>) -> Option<(i32, f32, bool)> {
    if depth > 5 || !visible(base, w) {
        return None;
    }
    let count = r32(w + 0x16C) as i32;
    let arr = r64(w + 0x170);
    if !(1..=512).contains(&count) || !ptr(arr) {
        return None;
    }
    let is_list = dyn_list(base, w);
    let mut best: Option<(i32, f32, bool)> = None;
    for i in 0..count {
        let c = r64(arr + 8 * i as usize);
        if !visible(base, c) {
            continue;
        }
        if let Some(found) = list_item(base, c, px, py, depth + 1, clip) {
            if best.is_none_or(|b| found.1 < b.1) {
                best = Some(found);
            }
        }
        if is_list && has_highlight(base, c, 0) {
            if let Some(r) = bounds(base, c).filter(|r| visible_in_clip(*r, clip, px, py)) {
                if let Some(area) = contains(r, px, py) {
                    if best.is_none_or(|b| area < b.1) {
                        let id = item_id(base, w, i);
                        if id != -1 {
                            best = Some((id, area, !inside(r, clip)));
                        }
                    }
                }
            }
        }
    }
    best
}

/// The visible direct row of `w` under the point, by index (lists whose controller can't be asked),
/// through single-child scroll containers (carousels of cards).
fn row_under(base: usize, mut w: usize, px: f32, py: f32) -> Option<(i32, f32, bool)> {
    let clip = bounds(base, w);
    if !visible(base, w) {
        return None;
    }
    for _ in 0..2 {
        let arr = r64(w + 0x170);
        if r32(w + 0x16C) == 1 && ptr(arr) {
            let only = r64(arr);
            if visible(base, only) && r32(only + 0x16C) > 1 {
                w = only;
                continue;
            }
        }
        break;
    }
    let count = r32(w + 0x16C) as i32;
    let arr = r64(w + 0x170);
    if !(1..=512).contains(&count) || !ptr(arr) {
        return None;
    }
    let mut best: Option<(i32, f32, bool)> = None;
    for i in 0..count {
        let c = r64(arr + 8 * i as usize);
        if !visible(base, c) || !has_highlight(base, c, 0) {
            continue;
        }
        if let Some(r) = bounds(base, c).filter(|r| visible_in_clip(*r, clip, px, py)) {
            if let Some(area) = contains(r, px, py) {
                if best.is_none_or(|b| area < b.1) {
                    best = Some((i, area, !inside(r, clip)));
                }
            }
        }
    }
    best
}

/// Whether `is_focusable` may be called on `node`: it calls the vtable `+0x18` of every entry of
/// the list at `+0x78` ({entries, u16 count}) unchecked, and some nodes hold other values there.
fn focusable_safe(base: usize, node: usize) -> bool {
    let list = r64(node + 0x78);
    if list == 0 {
        return true;
    }
    if !ptr(list) {
        return false;
    }
    let entries = r64(list);
    let count = r16(list + 8) as usize;
    if count == 0 {
        return true;
    }
    count <= 64 && ptr(entries) && (0..count).all(|i| {
        let e = r64(entries + 8 * i);
        e == 0 || obj(base, e)
    })
}

#[derive(Clone, Copy)]
enum Act {
    Widget { root: usize, widget: usize, mgr: bool },
    Item { root: usize, list: usize, list_widget: usize, id: i32, mgr: bool },
}

struct Pick {
    area: f32,
    clipped: bool,
    act: Act,
}

fn consider(best: &mut Option<Pick>, area: f32, clipped: bool, act: Act) {
    if area > 0.0 && best.as_ref().is_none_or(|b| area < b.area) {
        *best = Some(Pick { area, clipped, act });
    }
}

fn layout(mgr: bool) -> (usize, usize, usize, usize) {
    if mgr { (0x58, 0x60, 0x198, IS_FOCUSABLE_MGR) } else { (0x60, 0x68, 0x1A8, IS_FOCUSABLE_CTRL) }
}

fn is_focusable(base: usize, f: usize, node: usize) -> bool {
    // SAFETY: the game's is_focusable (prologue checked), on a node that passed focusable_safe.
    unsafe { core::mem::transmute::<usize, unsafe extern "system" fn(usize) -> u8>(base + f)(node) != 0 }
}

#[allow(clippy::too_many_arguments)]
fn tree(base: usize, root: usize, node: usize, mgr: bool, px: f32, py: f32, depth: usize, best: &mut Option<Pick>) {
    if depth > 6 || !obj(base, node) || !focus_active(node) {
        return;
    }
    let (kids_at, count_at, list_at, focusable) = layout(mgr);
    let count = r16(node + count_at) as usize;
    let kids = r64(node + kids_at);
    if count > 0 && count <= 256 && ptr(kids) {
        for i in 0..count {
            let child = r64(kids + 8 * i);
            if !obj(base, child) || !focus_active(child) {
                continue;
            }
            let Some(cw) = widget_of(r64(child + 0x30)) else { continue };
            if !visible(base, cw) {
                continue;
            }
            let sub = r16(child + count_at);
            if sub > 0 {
                tree(base, root, child, mgr, px, py, depth + 1, best);
            }
            if !focusable_safe(base, child) || !is_focusable(base, focusable, child) {
                continue;
            }
            if r32(child + list_at) != 0 {
                if let Some((id, area, clipped)) = list_item(base, cw, px, py, 0, bounds(base, cw)) {
                    consider(best, area, clipped, Act::Item { root, list: child, list_widget: cw, id, mgr });
                }
            } else if sub == 0 {
                if let Some(area) = bounds(base, cw).and_then(|r| contains(r, px, py)) {
                    consider(best, area, false, Act::Widget { root, widget: cw, mgr });
                }
            }
        }
    } else if r32(node + list_at) != 0 {
        if let Some(nw) = widget_of(r64(node + 0x30)) {
            let safe = focusable_safe(base, node);
            let listed = if safe && is_focusable(base, focusable, node) { list_item(base, nw, px, py, 0, bounds(base, nw)) } else { None };
            match listed {
                Some((id, area, clipped)) => consider(best, area, clipped, Act::Item { root, list: node, list_widget: nw, id, mgr }),
                // A list whose controller can't be asked (the pause menu's): the game's ids of
                // nested rows first, else the direct row under the pointer by index.
                None if !safe => {
                    let found = list_item(base, nw, px, py, 0, bounds(base, nw)).or_else(|| row_under(base, nw, px, py));
                    if let Some((id, area, clipped)) = found {
                        consider(best, area, clipped, Act::Item { root, list: node, list_widget: nw, id, mgr });
                    }
                }
                None => {}
            }
        }
    }
}

#[repr(C)]
struct Target {
    widget: usize,
    slot: i32,
    sub: i32,
    id0: i32,
    id1: i32,
}

/// What [`walk`] found.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Under {
    /// The hover doesn't work this menu, or not yet (for click gating).
    Unready,
    /// Nothing, or it was not looked for.
    Nothing,
    /// A click's item, but the game may have another one marked still. The click has to wait: it takes the marked one.
    Soon,
    Item,
}

/// One UI system's turn: moves the focus to what's under the pointer, when the menu holds still and
/// the pointer moved, or for a click in a shop (`look`).
fn walk(base: usize, i: usize, entries: &[(usize, usize)], now: u64, nx: f32, ny: f32, look: bool) -> Under {
    let count: usize = entries.iter().map(|e| e.0).sum();
    let sig = signature(entries);
    if SIG[i].swap(sig, Ordering::Relaxed) != sig {
        SIG_SINCE[i].store(now, Ordering::Relaxed);
    }
    let steady = now.saturating_sub(SIG_SINCE[i].load(Ordering::Relaxed)) >= STEADY_MS;
    let open = now.saturating_sub(FREE_SINCE.load(Ordering::Relaxed)) >= MIN_OPEN_MS;
    if !steady || !open || !(1..=256).contains(&count) {
        return Under::Unready;
    }
    if !look && holds(now) {
        return Under::Nothing;
    }
    if look && LOOK_IN.load(Ordering::Relaxed) != 0 {
        // Found in the last frame, and the focus asked for: is it marked?
        let list = ASKED_LIST.load(Ordering::Relaxed);
        return if LOOK_IN.load(Ordering::Relaxed) != i + 1 || (list != 0 && !obj(base, list)) {
            Under::Nothing
        } else if list == 0 || r32(list + ASKED_CUR.load(Ordering::Relaxed)) == ASKED_ID.load(Ordering::Relaxed) {
            Under::Item
        } else {
            Under::Soon
        };
    }
    let key = (u64::from(nx.to_bits()) << 32) | u64::from(ny.to_bits());
    if LAST_PTR[i].swap(key, Ordering::Relaxed) == key && !look {
        return Under::Nothing;
    }
    let locked = LOCKED.load(Ordering::Acquire);
    if locked != LOCK_NONE {
        let (lx, ly) = (f32::from_bits(LOCK_X.load(Ordering::Relaxed)), f32::from_bits(LOCK_Y.load(Ordering::Relaxed)));
        let far = if locked == LOCK_KEY { KEY_LOCK_MOVE } else { WHEEL_LOCK_MOVE };
        let near = (nx - lx).abs() < far && (ny - ly).abs() < far;
        if near && look && locked == LOCK_PICKED {
            return Under::Item;
        }
        if near && look && locked == LOCK_SHOWN {
            // The hover asked for it, and the list may have moved on under the pointer.
            LOOK_IN.store(i + 1, Ordering::Relaxed);
            return Under::Soon;
        }
        if near && !look {
            return Under::Nothing;
        }
        LOCKED.store(LOCK_NONE, Ordering::Relaxed);
    }
    WALKS.fetch_add(1, Ordering::Relaxed);
    let mut best: Option<Pick> = None;
    for &(n, screens) in entries {
        for s in 0..n {
            let wrapper = r64(screens + 8 * s);
            if !ptr(wrapper) {
                continue;
            }
            let kind = r8(wrapper + 8);
            let o = r64(wrapper);
            if kind > 1 || !obj(base, o) || !focus_active(o) {
                continue;
            }
            let Some(root_w) = widget_of(r64(o + 0x30)) else { continue };
            if !visible(base, root_w) {
                continue;
            }
            let (px, py) = match bounds(base, top_root(root_w)) {
                Some([rx, ry, rw, rh]) => (rx + nx * rw, ry + ny * rh),
                None => (nx, ny),
            };
            tree(base, o, o, kind == 1, px, py, 0, &mut best);
        }
    }
    let Some(Pick { act, clipped, .. }) = best else {
        ON_ITEM.store(false, Ordering::Relaxed);
        return Under::Nothing;
    };
    ON_ITEM.store(true, Ordering::Relaxed);
    // An edge card only partly in view: the game scrolls it in; hold still until the pointer moves,
    // or the carousel runs on to its end.
    if clipped {
        LOCK_X.store(nx.to_bits(), Ordering::Relaxed);
        LOCK_Y.store(ny.to_bits(), Ordering::Relaxed);
        LOCKED.store(LOCK_SHOWN, Ordering::Release);
    }
    if look {
        LOOK_IN.store(i + 1, Ordering::Relaxed);
    }
    ASKED_LIST.store(0, Ordering::Relaxed);
    let target = |w: usize| Target { widget: w, slot: -1, sub: -1, id0: -1, id1: -1 };
    // SAFETY: the game's focus setters (prologues checked), on the tree's own objects.
    unsafe {
        let set_ctrl: unsafe extern "system" fn(usize, *const Target, u32) = core::mem::transmute(base + CTRL_SET_TARGET);
        let set_mgr: unsafe extern "system" fn(usize, *const Target, u32) = core::mem::transmute(base + MGR_SET_TARGET);
        let focus_ctrl: unsafe extern "system" fn(usize, u32, u8) = core::mem::transmute(base + CTRL_PROCESS_FOCUS);
        let focus_mgr: unsafe extern "system" fn(usize, u32, u8) = core::mem::transmute(base + MGR_PROCESS_FOCUS);
        let set = |root: usize, w: usize, mgr: bool| {
            let t = target(w);
            if mgr { set_mgr(root, &t, 2) } else { set_ctrl(root, &t, 3) }
        };
        match act {
            Act::Widget { root, widget, mgr } => {
                set(root, widget, mgr);
                FOCUS_MOVES.fetch_add(1, Ordering::Relaxed);
            }
            Act::Item { root, list, list_widget, id, mgr } => {
                if list != root {
                    set(root, list_widget, mgr);
                }
                // The list's current item (+0x19C controller / +0x190 manager) and its request
                // (+0x180 / +0x178, then -1): written, then the game's ProcessFocus takes it.
                let (cur, req) = if mgr { (0x190, 0x178) } else { (0x19C, 0x180) };
                let repeat = LAST_LIST.swap(list, Ordering::Relaxed) == list && LAST_ITEM.swap(id as u32, Ordering::Relaxed) == id as u32;
                if !repeat {
                    LAST_ITEM.store(id as u32, Ordering::Relaxed);
                }
                ASKED_LIST.store(list, Ordering::Relaxed);
                ASKED_CUR.store(cur, Ordering::Relaxed);
                ASKED_ID.store(id as u32, Ordering::Relaxed);
                if (!repeat || look) && r32(list + cur) as i32 != id {
                    ((list + req) as *mut u32).write_unaligned(id as u32);
                    ((list + req + 4) as *mut u32).write_unaligned(u32::MAX);
                    if mgr { focus_mgr(list, 2, 1) } else { focus_ctrl(list, 3, 1) }
                    FOCUS_MOVES.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    if look { Under::Soon } else { Under::Item }
}

// --- Settings: the rows' < > arrows, 1-10 slider bars and the list's scrollbar --------------------
//
// The Settings screen is a controller (vtable 0x1461B9F10) whose widget is a scroll viewport holding
// one dyn list (0x14631B060); the list's rows each hold a value cluster (0x14631AD00) whose children
// [3] and [4] are the `<` and `>` arrows (0x146310470). A click on an arrow (held: repeats) or a drag
// along a slider bar becomes native Left / Right presses for the focused row, the keys the game
// itself reads (FRONTEND_LEFT / GAME_MENU_DECREASE_SLIDER and the right ones). A press on the strip
// right of the list, or a drag down it, moves the focus to that share of the list's items (the
// controller's +0x1A8 holds all of them, not only the rows built), which scrolls them into view.
// The focus moves through the same request + ProcessFocus as the hover. No hooks of its own.

const SETTINGS_CTRL: usize = 0x061B_9F10;
const SETTINGS_DYN_LIST: usize = 0x0631_B060;
const SETTINGS_CLUSTER: usize = 0x0631_AD00;
const SETTINGS_ARROW: usize = 0x0631_0470;
/// A held arrow repeats after this long, then every ARROW_REPEAT_MS.
const ARROW_FIRST_MS: u64 = 280;
const ARROW_REPEAT_MS: u64 = 145;
/// The scrollbar strip: from just left of the list's right edge to this far right (share of the
/// window's width).
const TRACK_LEFT: f32 = 0.004;
const TRACK_RIGHT: f32 = 0.022;

const DRAG_NONE: u8 = 0;
const DRAG_ARROW: u8 = 1;
const DRAG_SLIDER: u8 = 2;
const DRAG_TRACK: u8 = 3;

/// The left button (from the step), and as the last frame saw it.
static BUTTON: AtomicBool = AtomicBool::new(false);
static PREV_BUTTON: AtomicBool = AtomicBool::new(false);
/// The pointer is over a Settings control (the left button goes to it).
static ON_CONTROL: AtomicBool = AtomicBool::new(false);
/// The pointer position the last hit test ran for.
static CONTROL_PTR: AtomicU64 = AtomicU64::new(u64::MAX);
/// Left / right steps for the step to press (negative: left).
static LR_STEPS: AtomicI32 = AtomicI32::new(0);
/// What the held left button is doing: DRAG_*; an arrow's direction and next repeat; a slider's
/// anchor x and pixels per step (f32 bits).
static DRAG: AtomicU8 = AtomicU8::new(DRAG_NONE);
static DRAG_DIR: AtomicI32 = AtomicI32::new(0);
static DRAG_NEXT: AtomicU64 = AtomicU64::new(0);
static SLIDER_X: AtomicU32 = AtomicU32::new(0);
static SLIDER_STEP: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy)]
struct SettingsList {
    ctrl: usize,
    root: usize,
    inner: usize,
}

#[derive(Clone, Copy)]
enum Hit {
    /// `<` (-1) or `>` (+1).
    Arrow(i32),
    /// The value / slider bar, this wide (pixels).
    Slider(f32),
}

/// The Settings list's dyn list: the viewport's only child, or the widget itself.
fn settings_inner(base: usize, root: usize) -> Option<usize> {
    if !visible(base, root) {
        return None;
    }
    let count = r32(root + 0x16C) as i32;
    let arr = r64(root + 0x170);
    if count == 1 && ptr(arr) {
        let only = r64(arr);
        if visible(base, only) && r64(only) == base + SETTINGS_DYN_LIST && (2..=512).contains(&(r32(only + 0x16C) as i32)) {
            return Some(only);
        }
    }
    (r64(root) == base + SETTINGS_DYN_LIST && (2..=512).contains(&count)).then_some(root)
}

/// The Settings controller on the screen stack, if it has the focus.
fn settings_list(base: usize, entries: &[(usize, usize)]) -> Option<SettingsList> {
    for &(n, screens) in entries {
        for s in 0..n {
            let wrapper = r64(screens + 8 * s);
            if !ptr(wrapper) || r8(wrapper + 8) != 0 {
                continue;
            }
            let ctrl = r64(wrapper);
            if !obj(base, ctrl) || r64(ctrl) != base + SETTINGS_CTRL || !focus_active(ctrl) {
                continue;
            }
            let Some(root) = widget_of(r64(ctrl + 0x30)) else { continue };
            if let Some(inner) = settings_inner(base, root) {
                return Some(SettingsList { ctrl, root, inner });
            }
        }
    }
    None
}

/// The list's selectable rows (widget, item id), section headers left out.
fn settings_rows(base: usize, inner: usize) -> Vec<(usize, i32)> {
    let count = r32(inner + 0x16C) as i32;
    let arr = r64(inner + 0x170);
    let mut rows = Vec::new();
    if !(1..=512).contains(&count) || !ptr(arr) {
        return rows;
    }
    let is_list = dyn_list(base, inner);
    for i in 0..count {
        let c = r64(arr + 8 * i as usize);
        if !visible(base, c) || !has_highlight(base, c, 0) {
            continue;
        }
        let id = if is_list { item_id(base, inner, i) } else { i };
        if id >= 0 {
            rows.push((c, id));
        }
    }
    rows
}

/// A row's `<` / `>` arrow or its value / slider bar under the point.
fn row_hit(base: usize, w: usize, px: f32, py: f32, depth: usize) -> Option<Hit> {
    if depth > 3 || !visible(base, w) {
        return None;
    }
    let count = r32(w + 0x16C) as usize;
    let arr = r64(w + 0x170);
    if count == 0 || count > 16 || !ptr(arr) {
        return None;
    }
    if r64(w) == base + SETTINGS_CLUSTER && count >= 5 {
        let mut left_x = None;
        for (idx, dir) in [(3usize, -1i32), (4, 1)] {
            let arrow = r64(arr + 8 * idx);
            if visible(base, arrow) && r64(arrow) == base + SETTINGS_ARROW {
                if let Some(r) = bounds(base, arrow) {
                    if idx == 3 {
                        left_x = Some(r[0]);
                    }
                    if contains(r, px, py).is_some() {
                        return Some(Hit::Arrow(dir));
                    }
                }
            }
        }
        // Left of `<` inside the cluster: the value / slider bar.
        if let Some([cx, cy, cw, ch]) = bounds(base, w) {
            let bar_end = left_x.unwrap_or(cx + cw);
            if px >= cx - 120.0 && px < bar_end && py >= cy && py <= cy + ch {
                return Some(Hit::Slider((bar_end - cx).max(160.0)));
            }
        }
    }
    for i in 0..count {
        if let Some(hit) = row_hit(base, r64(arr + 8 * i), px, py, depth + 1) {
            return Some(hit);
        }
    }
    // A bare 1-10 bar with no arrows: the row's child [2], wide (on/off boxes are 64 x 64).
    if depth == 0 && count >= 3 {
        let bar = r64(arr + 16);
        if visible(base, bar) {
            if let Some(r) = bounds(base, bar) {
                if r[2] >= 180.0 && contains(r, px, py).is_some() {
                    return Some(Hit::Slider(r[2]));
                }
            }
        }
    }
    None
}

/// The scrollbar strip, as shares of the window: (x0, x1, y0, y1).
fn track(base: usize, root: usize) -> Option<(f32, f32, f32, f32)> {
    let [rx, ry, rw, rh] = bounds(base, root)?;
    let [tx, ty, tw, th] = bounds(base, top_root(root))?;
    if tw <= 1.0 || th <= 1.0 || rw <= 1.0 || rh <= 1.0 {
        return None;
    }
    let right = (rx + rw - tx) / tw;
    Some((right - TRACK_LEFT, right + TRACK_RIGHT, (ry - ty) / th, (ry + rh - ty) / th))
}

/// Asks the Settings controller to focus item `id` (it scrolls the item into view).
fn focus_item(base: usize, ctrl: usize, id: i32) {
    if r32(ctrl + 0x19C) as i32 == id {
        return;
    }
    LAST_LIST.store(ctrl, Ordering::Relaxed);
    LAST_ITEM.store(id as u32, Ordering::Relaxed);
    // SAFETY: the controller's request fields, then the game's ProcessFocus (prologue checked), as
    // the hover does.
    unsafe {
        ((ctrl + 0x180) as *mut u32).write_unaligned(id as u32);
        ((ctrl + 0x184) as *mut u32).write_unaligned(u32::MAX);
        let focus_ctrl: unsafe extern "system" fn(usize, u32, u8) = core::mem::transmute(base + CTRL_PROCESS_FOCUS);
        focus_ctrl(ctrl, 3, 1);
    }
    FOCUS_MOVES.fetch_add(1, Ordering::Relaxed);
}

/// The scrollbar at height `ny`: the focus goes to that share of all the list's items. Rows outside
/// the built window: the window's nearest edge row, so the list moves toward it each frame and stops
/// once it is built (no running on, as a middle-click scroll would).
fn scroll_to(base: usize, list: SettingsList, y0: f32, y1: f32, ny: f32) {
    let rows = settings_rows(base, list.inner);
    if rows.len() < 2 || y1 <= y0 {
        return;
    }
    let (first, last) = (rows[0].1, rows[rows.len() - 1].1);
    let all = r32(list.ctrl + 0x1A8) as i32;
    let total = if (2..=512).contains(&all) { all } else { (last + 1).max(rows.len() as i32) };
    let t = ((ny - y0) / (y1 - y0)).clamp(0.0, 1.0);
    let want = ((t * (total - 1) as f32 + 0.5) as i32).clamp(0, total - 1);
    let id = if want <= first {
        first
    } else if want >= last {
        last
    } else {
        rows.iter().map(|r| r.1).min_by_key(|id| (id - want).abs()).unwrap_or(want)
    };
    focus_item(base, list.ctrl, id);
}

/// One frame of the Settings controls. Returns whether the Settings list is up.
fn settings_controls(base: usize, entries: &[(usize, usize)], now: u64, nx: f32, ny: f32) -> bool {
    let Some(list) = settings_list(base, entries) else { return false };
    let button = BUTTON.load(Ordering::Relaxed);
    let pressed = button && !PREV_BUTTON.load(Ordering::Relaxed);
    if !button {
        DRAG.store(DRAG_NONE, Ordering::Relaxed);
    }
    let (px, py) = match bounds(base, top_root(list.root)) {
        Some([rx, ry, rw, rh]) => (rx + nx * rw, ry + ny * rh),
        None => (nx, ny),
    };
    let strip = track(base, list.root);
    let on_track = strip.is_some_and(|(x0, x1, y0, y1)| nx >= x0 && nx <= x1 && ny >= y0 && ny <= y1);
    // What is under the pointer: only looked up when it moved, or on a press.
    let key = (u64::from(nx.to_bits()) << 32) | u64::from(ny.to_bits());
    let moved = CONTROL_PTR.swap(key, Ordering::Relaxed) != key;
    let mut hit: Option<(Hit, i32)> = None;
    if !on_track && (moved || pressed) && DRAG.load(Ordering::Relaxed) == DRAG_NONE {
        let clip = bounds(base, list.root);
        for (row, id) in settings_rows(base, list.inner) {
            let Some(r) = bounds(base, row) else { continue };
            if !visible_in_clip(r, clip, px, py) || contains(r, px, py).is_none() {
                continue;
            }
            hit = row_hit(base, row, px, py, 0).map(|h| (h, id));
            break;
        }
    }
    if DRAG.load(Ordering::Relaxed) == DRAG_NONE && (moved || pressed) {
        ON_CONTROL.store(on_track || hit.is_some(), Ordering::Relaxed);
    }
    if pressed {
        if on_track {
            DRAG.store(DRAG_TRACK, Ordering::Relaxed);
        } else if let Some((h, id)) = hit {
            focus_item(base, list.ctrl, id);
            match h {
                Hit::Arrow(dir) => {
                    LR_STEPS.fetch_add(dir, Ordering::Relaxed);
                    DRAG_DIR.store(dir, Ordering::Relaxed);
                    DRAG_NEXT.store(now + ARROW_FIRST_MS, Ordering::Relaxed);
                    DRAG.store(DRAG_ARROW, Ordering::Relaxed);
                }
                Hit::Slider(width) => {
                    SLIDER_X.store(px.to_bits(), Ordering::Relaxed);
                    SLIDER_STEP.store((width / 10.0).clamp(18.0, 48.0).to_bits(), Ordering::Relaxed);
                    DRAG.store(DRAG_SLIDER, Ordering::Relaxed);
                }
            }
        }
    }
    if !button {
        return true;
    }
    match DRAG.load(Ordering::Relaxed) {
        DRAG_ARROW if now >= DRAG_NEXT.load(Ordering::Relaxed) => {
            LR_STEPS.fetch_add(DRAG_DIR.load(Ordering::Relaxed), Ordering::Relaxed);
            DRAG_NEXT.store(now + ARROW_REPEAT_MS, Ordering::Relaxed);
        }
        DRAG_SLIDER => {
            let anchor = f32::from_bits(SLIDER_X.load(Ordering::Relaxed));
            let step = f32::from_bits(SLIDER_STEP.load(Ordering::Relaxed));
            let steps = ((px - anchor) / step) as i32;
            if steps != 0 {
                SLIDER_X.store((anchor + steps as f32 * step).to_bits(), Ordering::Relaxed);
                LR_STEPS.fetch_add(steps, Ordering::Relaxed);
            }
        }
        DRAG_TRACK => {
            if let Some((_, _, y0, y1)) = strip {
                scroll_to(base, list, y0, y1, ny);
            }
            // The rows move under a still pointer: the hover waits until it moves away.
            wheel_moved();
        }
        _ => {}
    }
    true
}

// --- Tab bars (RefinedVI) -------------------------------------------------------------------------
//
// The tabs at the top of Settings and of the map (Jason & Lucia / Map / Brief / Progress) are in no
// focus tree: the game only changes them with its previous / next tab buttons. So a click on a tab
// becomes as many presses of those as there are tabs from the current one to it ([`crate::tabs`]).

/// Tab bars lie within this share of the screen from the top. In a shop they can be anywhere (the barber's are at the
/// bottom), and so can a row of things to buy: there a tab bar is known by the class of its tabs, and only the id
/// above them says which one is the current one.
const TAB_STRIP: f32 = 0.12;
const SHOP_TAB: usize = 0x0631_4590;
const NO_TAB: u64 = u64::MAX;
/// A click for the UI's thread to look at: x and y, f32 bits.
static TAB_ASK: AtomicU64 = AtomicU64::new(NO_TAB);
/// When it was made, and how long it waits for the page to be finished.
static TAB_ASKED: AtomicU64 = AtomicU64::new(0);
const TAB_WAIT_MS: u64 = 500;
/// Its answer: the click was on a tab (or on a name of the page Jason & Lucia), and that tab is so many to the
/// right of the current one.
static TAB_HIT: AtomicBool = AtomicBool::new(false);
static TAB_STEPS: AtomicI32 = AtomicI32::new(0);

/// The left button went down at this point of the screen (0..1), in a menu or on the map.
pub fn press_at(x: f32, y: f32) {
    TAB_HIT.store(false, Ordering::Release);
    if installed() {
        TAB_ASKED.store(host::sys::now_ms(), Ordering::Relaxed);
        TAB_ASK.store((u64::from(x.to_bits()) << 32) | u64::from(y.to_bits()), Ordering::Release);
    }
}

/// The press now held was on a tab: it is no click on the map, and drags nothing.
pub fn on_tab() -> bool {
    TAB_HIT.load(Ordering::Acquire)
}

// The icons at the left edge of the map are a list like the pause menu's first page, which only the D-pad moves
// through. The map has the pointer there: a click on one set a waypoint in the middle of the screen. Now it
// is as many presses of Up or Down as there are rows from the picked one to it, and on the picked one Right,
// which opens it.

/// What only the picked row of that list shows: its icon in motion (the widget's id).
const PICKED_ROW: u32 = 0x8DF6_5026;
/// A click there for the UI's thread to look at, as [`TAB_ASK`], and its answer: on the list, and so many rows
/// from the picked one ([`NO_ROW`]: between two of them).
static ROW_ASK: AtomicU64 = AtomicU64::new(NO_TAB);
static ROW_HIT: AtomicBool = AtomicBool::new(false);
static ROW_STEPS: AtomicI32 = AtomicI32::new(NO_ROW);
const NO_ROW: i32 = i32::MIN;

/// The left button went down at this point of the map (0..1).
pub fn press_on_map(x: f32, y: f32) {
    ROW_HIT.store(false, Ordering::Release);
    ROW_STEPS.store(NO_ROW, Ordering::Release);
    press_at(x, y);
    if installed() {
        ROW_ASK.store((u64::from(x.to_bits()) << 32) | u64::from(y.to_bits()), Ordering::Release);
    }
}

/// The press now held is no click on the map, and drags nothing: it was on a tab or on the list.
pub fn press_taken() -> bool {
    on_tab() || ROW_HIT.load(Ordering::Acquire)
}

/// Rows of the map's list to go down (negative: up; 0: the picked one was clicked).
pub fn take_row_steps() -> Option<i32> {
    Some(ROW_STEPS.swap(NO_ROW, Ordering::AcqRel)).filter(|&n| n != NO_ROW)
}

/// Whether a widget with this id shows in the tree under `w`.
fn shows(base: usize, w: usize, id: u32, depth: usize) -> bool {
    depth < 4 && visible(base, w) && (r32(w + 0x134) == id || children(base, w).into_iter().any(|c| shows(base, c, id, depth + 1)))
}

fn map_list_clicked(base: usize, entries: &[(usize, usize)], nx: f32, ny: f32) {
    for &(n, screens) in entries {
        for s in 0..n {
            let wrapper = r64(screens + 8 * s);
            if !ptr(wrapper) || r8(wrapper + 8) != 0 || !obj(base, r64(wrapper)) {
                continue;
            }
            let Some(list) = widget_of(r64(r64(wrapper) + 0x30)).filter(|&w| visible(base, w)) else { continue };
            let (Some(at), Some(screen)) = (bounds(base, list), bounds(base, top_root(list))) else { continue };
            let Some((px, py)) = crate::tabs::on_edge_list(at, screen, nx, ny) else { continue };
            let rows = children(base, list);
            let picked = rows.iter().position(|&r| shows(base, r, PICKED_ROW, 0));
            let places: Vec<Option<[f32; 4]>> = rows.iter().map(|&r| bounds(base, r).filter(|_| visible(base, r))).collect();
            ROW_STEPS.store(crate::tabs::rows_to(&places, picked, px, py).unwrap_or(NO_ROW), Ordering::Release);
            ROW_HIT.store(true, Ordering::Release);
            return;
        }
    }
}

/// Presses of the next-tab key to send (negative: of the previous-tab key).
pub fn take_tab_steps() -> i32 {
    TAB_STEPS.swap(0, Ordering::AcqRel)
}

fn children(base: usize, w: usize) -> Vec<usize> {
    let count = r32(w + 0x16C) as i32;
    let arr = r64(w + 0x170);
    if !(1..=64).contains(&count) || !ptr(arr) {
        return Vec::new();
    }
    (0..count as usize).map(|i| r64(arr + 8 * i)).filter(|&c| obj(base, c)).collect()
}

/// How many visible widgets `w` is made of; `left`: how many more may be looked at (no tab has many).
fn visible_parts(base: usize, w: usize, depth: usize, left: &mut usize) -> usize {
    if depth > 4 || *left == 0 || !visible(base, w) {
        return 0;
    }
    *left -= 1;
    1 + children(base, w).into_iter().map(|c| visible_parts(base, c, depth + 1, left)).sum::<usize>()
}

/// The tab bar at the point in the tree under `w` ([`crate::tabs::steps_to`]).
fn tab_bar(base: usize, w: usize, px: f32, py: f32, depth: usize) -> Option<i32> {
    if depth > 18 || !visible(base, w) {
        return None;
    }
    contains(bounds(base, w)?, px, py)?;
    let kids = children(base, w);
    let places: Vec<[f32; 4]> = kids.iter().filter_map(|&k| bounds(base, k)).collect();
    let shop = SHOP.load(Ordering::Relaxed);
    if places.len() == kids.len() && crate::tabs::row_at(&places, px, py) && kids.iter().all(|&k| r64(k) == r64(kids[0]))
        && (!shop || r64(kids[0]) == base + SHOP_TAB)
    {
        let mut left = if shop { 0 } else { 2000 };
        let tabs = kids.iter().zip(places).map(|(&k, at)| crate::tabs::Tab { at, id: r32(k + 0x134), parts: visible_parts(base, k, 0, &mut left) }).collect();
        let above = r64(w + 0x70);
        let id = if obj(base, above) { r32(above + 0x1D0) } else { 0 };
        if let Some(steps) = crate::tabs::steps_to(tabs, id, px, py) {
            return Some(steps);
        }
    }
    kids.into_iter().find_map(|k| tab_bar(base, k, px, py, depth + 1))
}

/// The roots of the widget trees that the screens on the stack are in, top first.
fn tops(base: usize, entries: &[(usize, usize)]) -> Vec<usize> {
    let mut out = Vec::new();
    for &(n, screens) in entries {
        for s in 0..n {
            let wrapper = r64(screens + 8 * s);
            if !ptr(wrapper) || r8(wrapper + 8) > 1 || !obj(base, r64(wrapper)) {
                continue;
            }
            let Some(w) = widget_of(r64(r64(wrapper) + 0x30)) else { continue };
            let top = top_root(w);
            if obj(base, top) && !out.contains(&top) {
                out.push(top);
            }
        }
    }
    out
}

fn tab_clicked(base: usize, entries: &[(usize, usize)], nx: f32, ny: f32) {
    for top in tops(base, entries) {
        let Some([x, y, w, h]) = bounds(base, top) else { continue };
        let (px, py) = (x + nx * w, y + ny * h);
        if ny >= TAB_STRIP && !SHOP.load(Ordering::Relaxed) {
            if let Some(way) = name_at(base, top, px, py, 0) {
                LR_STEPS.store(way, Ordering::Release);
                TAB_HIT.store(true, Ordering::Release);
                return;
            }
        } else if let Some(steps) = tab_bar(base, top, px, py, 0) {
            TAB_STEPS.store(steps, Ordering::Release);
            TAB_HIT.store(true, Ordering::Release);
            return;
        }
    }
}

// The page Jason & Lucia has their names at its two sides with an arrow beside each. They are in no focus tree
// either: the page only asks for Left and Right. A click on one is a press of that.

/// The two names' widgets (their ids), and which way each goes.
const NAMES: [(u32, i32); 2] = [(0x171F_7042, -1), (0xE52B_5357, 1)];

/// The way of the name at the point, in the tree under `w`.
fn name_at(base: usize, w: usize, px: f32, py: f32, depth: usize) -> Option<i32> {
    if depth > 14 || !visible(base, w) {
        return None;
    }
    contains(bounds(base, w)?, px, py)?;
    let id = r32(w + 0x134);
    if let Some(&(_, way)) = NAMES.iter().find(|n| n.0 == id) {
        return Some(way);
    }
    children(base, w).into_iter().find_map(|k| name_at(base, k, px, py, depth + 1))
}

/// Test builds (feature `look`): every widget of the screens that are up, to find out how a page is
/// built. The strip where tabs are is written with all that its widgets hold.
#[cfg(feature = "look")]
pub mod look {
    use super::*;

    static NAME: host::lock::Lock<Option<String>> = host::lock::Lock::new(None);

    pub fn ask(name: &str) {
        *NAME.lock() = Some(String::from(name));
        ask_dump();
    }

    pub(super) fn write(base: usize) {
        let Some(name) = NAME.lock().take() else { return };
        let mut out: Vec<String> = Vec::new();
        let mut seen: Vec<usize> = Vec::new();
        TEXTS_RAW.store(name.starts_with("scheme"), Ordering::Relaxed);
        for slot in &SYSTEMS {
            let ui = slot.load(Ordering::Relaxed);
            if !ptr(ui) || r64(ui) != base + UI_VTABLE {
                continue;
            }
            for top in tops(base, &stack(ui)) {
                if !seen.contains(&top) {
                    seen.push(top);
                    out.push(alloc::format!("== UI system {ui:#x}, root {top:#x}"));
                    let strip = bounds(base, top).map(|[_, y, _, h]| y + h * 0.13);
                    widget(base, top, 0, strip, &mut out);
                }
            }
        }
        out.push(String::new());
        let path = host::sys::WidePath::join(&[&host::sys::exe_dir()], &alloc::format!("RefinedVI-widgets-{name}.txt"));
        host::sys::write_file_atomic(&path, out.join("\n").as_bytes());
    }

    /// The bytes of the text widgets too: for a page whose name begins with "scheme".
    static TEXTS_RAW: AtomicBool = AtomicBool::new(false);

    /// A C string of three to 80 printable characters at `p`.
    fn words_at(p: usize) -> Option<String> {
        if p < 0x1_0000 || p >> 47 != 0 {
            return None;
        }
        let mut b = [0u8; 80];
        if !host::os::read_memory(p, &mut b) {
            return None;
        }
        let end = b.iter().position(|&c| c == 0)?;
        (end >= 3 && b[..end].iter().all(|c| matches!(c, 0x20..=0x7E))).then(|| String::from_utf8_lossy(&b[..end]).into_owned())
    }

    fn widget(base: usize, w: usize, depth: usize, strip: Option<f32>, out: &mut Vec<String>) {
        if depth > 24 || out.len() >= 24000 || !obj(base, w) {
            return;
        }
        let at = bounds(base, w);
        let up = visible(base, w);
        let n = r32(w + 0x16C) as i32;
        let pad = "  ".repeat(depth);
        out.push(alloc::format!(
            "{pad}{w:#x} {} fl {:#x} shown {} id {:#x} 1d0 {:#x} kids {n} {}",
            h_rel(base, r64(w)),
            r32(w + 0x148),
            u8::from(up),
            r32(w + 0x134),
            r32(w + 0x1D0),
            at.map_or(String::from("no bounds"), |[x, y, w, h]| alloc::format!("[{x:.1},{y:.1} {w:.1}x{h:.1}]"))
        ));
        if at.zip(strip).is_some_and(|([_, y, _, h], end)| up && y + h < end) {
            crate::peek::rows(out, w, 0x240, &pad);
        }
        // What a text or a button picture says, and where that is in it.
        let kind = r64(w).wrapping_sub(base);
        if up && matches!(kind, 0x061A_2C90 | 0x0619_D8F0) {
            for o in (0x60..0x300).step_by(8) {
                let p = r64(w + o);
                if let Some(t) = words_at(p) {
                    out.push(alloc::format!("{pad}  +{o:#x} says {t:?}"));
                } else if ptr(p) && o != 0x70 && r64(p).wrapping_sub(base) >= 0x0C00_0000 {
                    for q in (0..0x40).step_by(8) {
                        if let Some(t) = words_at(r64(p + q)) {
                            out.push(alloc::format!("{pad}  +{o:#x} -> +{q:#x} says {t:?}"));
                        }
                    }
                }
            }
            if TEXTS_RAW.load(Ordering::Relaxed) && kind == 0x061A_2C90 {
                crate::peek::rows(out, w + 0x120, 0x1E0, &pad);
            }
        }
        if up && (1..=512).contains(&n) {
            let arr = r64(w + 0x170);
            for i in 0..n as usize {
                widget(base, r64(arr + 8 * i), depth + 1, strip, out);
            }
        }
    }
}

// --- F11: the focus trees, to RefinedVI-menu-tree-<n>.txt ------------------------------------------

const DUMP_LINES: usize = 6000;

fn d_widget(base: usize, w: usize, px: f32, py: f32) -> String {
    if !ptr(w) {
        return alloc::format!("widget {w:#x} (not a pointer)");
    }
    let flags = r32(w + 0x148);
    let b = bounds(base, w);
    alloc::format!(
        "widget {w:#x} vt {} flags148 {flags:#x}{} b153 {} b155 {} visible {} bounds {} {}",
        h_rel(base, r64(w)),
        if flags & 0x400 != 0 { " (hidden)" } else { "" },
        r8(w + 0x153),
        r8(w + 0x155),
        visible(base, w),
        b.map_or(String::from("none"), |[x, y, bw, bh]| alloc::format!("[{x:.1},{y:.1} {bw:.1}x{bh:.1}]")),
        if b.and_then(|r| contains(r, px, py)).is_some() { "<== POINTER" } else { "" }
    )
}

fn d_list(base: usize, w: usize, px: f32, py: f32, depth: usize, out: &mut Vec<String>) {
    if depth > 5 || out.len() >= DUMP_LINES || !obj(base, w) {
        return;
    }
    let count = r32(w + 0x16C) as i32;
    let arr = r64(w + 0x170);
    if !(1..=512).contains(&count) || !ptr(arr) {
        return;
    }
    let is_list = dyn_list(base, w);
    let pad = "  ".repeat(depth + 3);
    out.push(alloc::format!("{pad}children of {w:#x}: {count} (dyn list: {is_list})"));
    for i in 0..count {
        if out.len() >= DUMP_LINES {
            return;
        }
        let c = r64(arr + 8 * i as usize);
        let id = if is_list && obj(base, c) { alloc::format!(" id0 {}", item_id(base, w, i)) } else { String::new() };
        out.push(alloc::format!("{pad}  [{i}]{id} {}", d_widget(base, c, px, py)));
        d_list(base, c, px, py, depth + 1, out);
    }
}

fn d_node(base: usize, node: usize, mgr: bool, px: f32, py: f32, depth: usize, out: &mut Vec<String>) {
    if depth > 8 || out.len() >= DUMP_LINES {
        return;
    }
    let pad = "  ".repeat(depth + 2);
    if !obj(base, node) {
        out.push(alloc::format!("{pad}node {node:#x}: not an object"));
        return;
    }
    let (kids_at, count_at, list_at, focusable) = layout(mgr);
    let safe = focusable_safe(base, node);
    let f = if safe { alloc::format!("{}", is_focusable(base, focusable, node)) } else { String::from("not asked (unsafe +0x78 list)") };
    let w = widget_of(r64(node + 0x30)).unwrap_or(0);
    let cur = if mgr { r32(node + 0x190) as i32 } else { r32(node + 0x19C) as i32 };
    let count = r16(node + count_at) as usize;
    out.push(alloc::format!(
        "{pad}{} node {node:#x} vt {} active {} children {count} list_flag {:#x} focusable {f} current_item {cur}",
        if mgr { "MGR" } else { "CTRL" },
        h_rel(base, r64(node)),
        focus_active(node),
        r32(node + list_at)
    ));
    out.push(alloc::format!("{pad}  {}", d_widget(base, w, px, py)));
    if r32(node + list_at) != 0 && w != 0 {
        d_list(base, w, px, py, 0, out);
    }
    let kids = r64(node + kids_at);
    if count > 0 && count <= 256 && ptr(kids) {
        for i in 0..count {
            d_node(base, r64(kids + 8 * i), mgr, px, py, depth + 1, out);
        }
    }
}

fn write_dump(base: usize, ui: usize, entries: &[(usize, usize)], nx: f32, ny: f32) {
    let n = DUMPS.fetch_add(1, Ordering::Relaxed) + 1;
    let mut out: Vec<String> = Vec::new();
    out.push(alloc::format!("menu focus trees: UI system {ui:#x} vt {}, pointer {nx:.4},{ny:.4}, {} stack entries", h_rel(base, r64(ui)), entries.len()));
    for (k, &(count, screens)) in entries.iter().enumerate() {
        out.push(alloc::format!("== stack entry {k} (top first): {count} screens at {screens:#x}"));
        for s in 0..count {
            let wrapper = r64(screens + 8 * s);
            let kind = r8(wrapper + 8);
            let o = r64(wrapper);
            let root = widget_of(r64(o + 0x30)).unwrap_or(0);
            let top = if root != 0 { top_root(root) } else { 0 };
            let tb = bounds(base, top);
            let (px, py) = match tb {
                Some([rx, ry, rw, rh]) => (rx + nx * rw, ry + ny * rh),
                None => (nx, ny),
            };
            out.push(alloc::format!("  screen {s}: kind {kind} object {o:#x} vt {} pointer at {px:.1},{py:.1}", h_rel(base, r64(o))));
            out.push(alloc::format!("    root {}", d_widget(base, root, px, py)));
            if kind <= 1 {
                d_node(base, o, kind == 1, px, py, 0, &mut out);
            }
        }
    }
    if out.len() >= DUMP_LINES {
        out.push(String::from("... cut"));
    }
    let mut text = out.join("\n");
    text.push('\n');
    let path = host::sys::WidePath::join(&[&host::sys::exe_dir()], &alloc::format!("RefinedVI-menu-tree-{n}.txt"));
    host::sys::write_file_atomic(&path, text.as_bytes());
}

// The shop component in the supported build's HUD table.
const HUD_MANAGER: usize = 0x0999_ABD8;
const HUD_STANDARD_STATE: usize = 0x04DF_8430;
const HUD_SHOP: u32 = 0x4CE0_2008;

fn hud_visible(base: usize, hash: u32) -> bool {
    let manager = r64(base + HUD_MANAGER);
    if !ptr(manager) {
        return false;
    }
    let entries = r64(manager + 0x20);
    let count = usize::from(r16(manager + 0x28));
    if !ptr(entries) || !(1..=4096).contains(&count) {
        return false;
    }
    let mut low = 0;
    let mut high = count;
    while low < high {
        let middle = low + (high - low) / 2;
        let entry = entries + middle * 16;
        match r32(entry).cmp(&hash) {
            core::cmp::Ordering::Less => low = middle + 1,
            core::cmp::Ordering::Greater => high = middle,
            core::cmp::Ordering::Equal => {
                let component = r64(entry + 8);
                if !ptr(component) {
                    return false;
                }
                let vtable = r64(component);
                return ptr(vtable) && r64(vtable + 0x28) == base + HUD_STANDARD_STATE
                    && r8(component + 0x3A) == 2 && r16(component + 0x38) == 0
                    && r32(component + 0x34) & 3 != 1;
            }
        }
    }
    false
}

pub fn shop_open(base: usize) -> bool {
    hud_visible(base, HUD_SHOP)
}

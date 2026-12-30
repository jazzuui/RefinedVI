//! RefinedVI as a mod of the port (`--features port-mod`): one DLL in the port's `mods` folder.
//!
//! The port (VODKA, and others of its family) loads its mods before the game is in memory, and maps
//! the game through Windows' own loader. So the start has two steps:
//!
//! 1. DllMain asks Windows to be told of every DLL loaded from now on. When that is the supported
//!    game image (its link time stamp and size), the port's own keyboard mode is switched off for this
//!    process, and the first bytes of the game's entry point become a jump to [`entry_stub`].
//! 2. The port binds the game's imports, makes its own changes and calls the entry point: the stub
//!    puts the bytes back, starts the runtime on the calling thread, as TrueKeys' patched exe did, and
//!    goes on into the game.
//!
//! Vodka Continued's Native renderer (the default from its 1.1.4 on) is another program: the game's exe
//! itself, which calls the port first. There the game is in memory before the mods are, so DllMain finds
//! it itself ([`program_is_the_game`]); from step 1's jump on everything is the same. Not tried in the
//! game yet, so it is only in builds with `--features native-renderer`.
//!
//! Nothing here may allocate before [`crate::truekeys_start`] has found the Windows functions: the
//! paths live in fixed buffers.
//!
//! The port's keyboard mode turns keys into a pretend controller and changes the same places in the
//! game. It is off when the bindings file it reads says `Enabled = 0`, so the process gets a small file
//! of our own as that file (LARP_MNK_BINDINGS). The player's bindings.ini is never written: without
//! this mod their keys are as they were. The port reads it before the game's first instruction; at the
//! entry point the setting goes back, for whoever looks for it later: other mods, and a program the
//! game starts.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::{truekeys_start, TRUEKEYS_IMPORT_DIR};

/// The supported build: its link time stamp, image size, entry point and import directory (the port
/// clears the last two in the copy it maps).
const BUILD_TIME_STAMP: u32 = 0x6AF7_83D4;
const BUILD_IMAGE_SIZE: u32 = 0x0B06_D000;
const BUILD_ENTRY: usize = 0x056A_1EC8;
const BUILD_IMPORT_DIR: [u32; 2] = [0x0679_1AB4, 0x564];

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleFileNameW(module: *mut c_void, out: *mut u16, size: u32) -> u32;
    #[cfg(feature = "native-renderer")]
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn CreateDirectoryW(path: *const u16, attributes: *const c_void) -> i32;
    fn CreateFileW(path: *const u16, access: u32, share: u32, security: *const c_void, creation: u32, flags: u32, template: usize) -> usize;
    fn ReadFile(file: usize, data: *mut u8, len: u32, done: *mut u32, overlapped: usize) -> i32;
    fn WriteFile(file: usize, data: *const u8, len: u32, done: *mut u32, overlapped: usize) -> i32;
    fn CloseHandle(handle: usize) -> i32;
    fn GetEnvironmentVariableW(name: *const u16, out: *mut u16, size: u32) -> u32;
    fn SetEnvironmentVariableW(name: *const u16, value: *const u16) -> i32;
    fn VirtualProtect(at: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
    fn FlushInstructionCache(process: usize, at: *const c_void, size: usize) -> i32;
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
}

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn LdrRegisterDllNotification(flags: u32, callback: unsafe extern "system" fn(u32, *const DllLoaded, *mut c_void), context: *mut c_void, cookie: *mut *mut c_void) -> i32;
}

/// LDR_DLL_LOADED_NOTIFICATION_DATA.
#[repr(C)]
struct DllLoaded {
    flags: u32,
    full_name: *const c_void,
    base_name: *const c_void,
    base: usize,
    size: u32,
}

const MAX_PATH_UNITS: usize = 1024;
/// The mod's own folder (`<mods>\RefinedVI\`), with the backslash; written once, in DllMain.
static mut DIR: [u16; MAX_PATH_UNITS] = [0; MAX_PATH_UNITS];
static DIR_LEN: AtomicUsize = AtomicUsize::new(0);
/// The game's base once its image was seen; the entry point the stub goes on to.
static GAME: AtomicUsize = AtomicUsize::new(0);
static ENTRY: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);

/// `jmp [rip+0]` and the address behind it.
const JUMP: usize = 14;
static mut ENTRY_BYTES: [u8; JUMP] = [0; JUMP];

/// The file that switches the port's keyboard mode off, and what is in it.
const OFF_FILE: &str = "port-keys-off.ini";
const OFF_TEXT: &str = "# RefinedVI makes this file. The port reads it in place of bindings.ini while RefinedVI runs,\r\n# so that two keyboard mods don't press the same keys. Your own bindings.ini stays as it is.\r\nEnabled = 0\r\n";

/// Copies `text` (ASCII) behind the first `at` units of `buf`, with the closing zero.
fn put(buf: &mut [u16; MAX_PATH_UNITS], at: usize, text: &str) -> bool {
    if at + text.len() + 1 > buf.len() {
        return false;
    }
    for (i, b) in text.bytes().enumerate() {
        buf[at + i] = u16::from(b);
    }
    buf[at + text.len()] = 0;
    true
}

/// `...\mods\RefinedVI.dll` -> `...\mods\RefinedVI\`: how many units, and the buffer changed to it.
fn own_folder(path: &mut [u16; MAX_PATH_UNITS], len: usize) -> Option<usize> {
    let name = path[..len].iter().rposition(|&c| c == u16::from(b'\\') || c == u16::from(b'/'))? + 1;
    let dot = path[name..len].iter().rposition(|&c| c == u16::from(b'.')).map_or(len, |i| name + i);
    if dot == name || dot + 1 >= path.len() {
        return None;
    }
    path[dot] = u16::from(b'\\');
    path[dot + 1] = 0;
    Some(dot + 1)
}

/// Finds the mod's folder and makes it. False: no folder, so the mod stays off.
unsafe fn find_folder(module: *mut c_void) -> bool {
    let dir = &mut *(&raw mut DIR);
    let len = GetModuleFileNameW(module, dir.as_mut_ptr(), dir.len() as u32) as usize;
    if len == 0 || len >= dir.len() {
        return false;
    }
    let Some(len) = own_folder(dir, len) else { return false };
    dir[len - 1] = 0;
    CreateDirectoryW(dir.as_ptr(), core::ptr::null());
    dir[len - 1] = u16::from(b'\\');
    DIR_LEN.store(len, Ordering::Release);
    true
}

/// The mod's folder, once DllMain has found it.
pub fn folder() -> &'static [u16] {
    // SAFETY: written in DllMain before the length is stored, never after.
    unsafe { &(&*(&raw const DIR))[..DIR_LEN.load(Ordering::Acquire)] }
}

/// A setting of the port that this mod changes for the port's start, and what it was before.
struct Setting {
    name: &'static str,
    changed: bool,
    /// Its value before, and how long that is; 0: it was not set.
    was: [u16; MAX_PATH_UNITS],
    len: usize,
}

/// Changed when the game's image is there ([`port_keys_off`]), back at the entry point. If they stayed,
/// everything the game starts would get them: the game itself, started again without this mod (Manage
/// Mods' Save & Restart), would have no keyboard at all.
static mut SETTINGS: [Setting; 2] = [Setting::new("LARP_MNK_BINDINGS"), Setting::new("LARP_PROMPTS")];

impl Setting {
    const fn new(name: &'static str) -> Self {
        Setting { name, changed: false, was: [0; MAX_PATH_UNITS], len: 0 }
    }

    /// False (nothing changed): Windows refused, or the old value is too long to keep.
    unsafe fn set(&mut self, value: &[u16; MAX_PATH_UNITS]) -> bool {
        let mut name = [0u16; MAX_PATH_UNITS];
        if !put(&mut name, 0, self.name) {
            return false;
        }
        let len = GetEnvironmentVariableW(name.as_ptr(), self.was.as_mut_ptr(), self.was.len() as u32) as usize;
        if len >= self.was.len() || SetEnvironmentVariableW(name.as_ptr(), value.as_ptr()) == 0 {
            return false;
        }
        self.len = len;
        self.changed = true;
        true
    }

    unsafe fn put_back(&mut self) {
        let mut name = [0u16; MAX_PATH_UNITS];
        if self.changed && put(&mut name, 0, self.name) {
            SetEnvironmentVariableW(name.as_ptr(), if self.len == 0 { core::ptr::null() } else { self.was.as_ptr() });
            self.changed = false;
        }
    }
}

unsafe fn settings_back() {
    for s in &mut *(&raw mut SETTINGS) {
        s.put_back();
    }
}

unsafe fn write_file(path: &[u16; MAX_PATH_UNITS], bytes: &[u8]) -> bool {
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const CREATE_ALWAYS: u32 = 2;
    let file = CreateFileW(path.as_ptr(), GENERIC_WRITE, 1, core::ptr::null(), CREATE_ALWAYS, 0x80, 0);
    if file == usize::MAX {
        return false;
    }
    let mut done = 0u32;
    let ok = WriteFile(file, bytes.as_ptr(), bytes.len() as u32, &mut done, 0) != 0 && done as usize == bytes.len();
    CloseHandle(file);
    ok
}

/// Points the port at our bindings file (`Enabled = 0`) and leaves the button pictures to us. Only
/// this process sees it. False (nothing changed): the file could not be written.
unsafe fn port_keys_off() -> bool {
    let mut path = [0u16; MAX_PATH_UNITS];
    let len = folder().len();
    path[..len].copy_from_slice(folder());
    if !put(&mut path, len, OFF_FILE) {
        return false;
    }
    let ok = write_file(&path, OFF_TEXT.as_bytes());
    let mut xbox = [0u16; MAX_PATH_UNITS];
    let [bindings, prompts] = &mut *(&raw mut SETTINGS);
    let ok = ok && put(&mut xbox, 0, "xbox") && bindings.set(&path) && prompts.set(&xbox);
    if !ok {
        settings_back();
    }
    ok
}

/// Whether the image just loaded is the supported game.
unsafe fn supported(base: usize, size: u32) -> bool {
    if base == 0 || size != BUILD_IMAGE_SIZE || (base as *const u16).read_unaligned() != 0x5A4D {
        return false;
    }
    let nt = ((base + 0x3C) as *const u32).read_unaligned() as usize;
    nt < 0x1000 && ((base + nt) as *const u32).read_unaligned() == 0x4550 && ((base + nt + 8) as *const u32).read_unaligned() == BUILD_TIME_STAMP
}

/// Whether the image just loaded is the game in another build, as the port maps it: without an entry point. Nothing
/// else that has none is this big.
unsafe fn another_build(base: usize, size: u32) -> bool {
    const BIG: u32 = 0x0600_0000;
    if base == 0 || size < BIG || (base as *const u16).read_unaligned() != 0x5A4D {
        return false;
    }
    let nt = ((base + 0x3C) as *const u32).read_unaligned() as usize;
    nt < 0x1000 && ((base + nt) as *const u32).read_unaligned() == 0x4550 && ((base + nt + 40) as *const u32).read_unaligned() == 0
}

const MAX_PAGE: usize = 0x8000;
static mut PAGE: [[u8; MAX_PAGE]; 2] = [[0; MAX_PAGE]; 2];
const OFF_ABOUT: &[u8] = b"about=RefinedVI doesn't know this version of the game, so it is off and the port's own keys work.";

/// The settings page's file for a game this mod doesn't know, from the one of an earlier start: it says that the mod is
/// off, and no longer which of its keys work the menus (Manage Mods would answer keys the game doesn't). How long it is;
/// None: too long.
fn page_when_off(old: &[u8], new: &mut [u8]) -> Option<usize> {
    let (mut len, mut told) = (0, false);
    for line in old.split_inclusive(|&b| b == b'\n') {
        if line.starts_with(b"menu_keys=") || line.starts_with(b"esc_back=") {
            continue;
        }
        let first = !told && line.starts_with(b"about=");
        for part in if first { [OFF_ABOUT, b"\n"] } else { [line, b""] } {
            new.get_mut(len..len + part.len())?.copy_from_slice(part);
            len += part.len();
        }
        told |= first;
    }
    Some(len)
}

/// The next start with a game it knows writes the file anew.
unsafe fn page_says_off() {
    let mut path = [0u16; MAX_PATH_UNITS];
    let len = folder().len();
    path[..len].copy_from_slice(folder());
    if !put(&mut path, len, truekeys_controls::keys_file::PAGE_FILE) {
        return;
    }
    const GENERIC_READ: u32 = 0x8000_0000;
    const OPEN_EXISTING: u32 = 3;
    let file = CreateFileW(path.as_ptr(), GENERIC_READ, 1, core::ptr::null(), OPEN_EXISTING, 0x80, 0);
    if file == usize::MAX {
        return;
    }
    let [old, new] = &mut *(&raw mut PAGE);
    let mut done = 0u32;
    let ok = ReadFile(file, old.as_mut_ptr(), old.len() as u32, &mut done, 0) != 0;
    CloseHandle(file);
    let old = &old[..done as usize];
    // As long as the space for it: there may be more of it.
    if !ok || old.is_empty() || old.len() == MAX_PAGE {
        return;
    }
    if let Some(len) = page_when_off(old, new) {
        if new[..len] != *old {
            write_file(&path, &new[..len]);
        }
    }
}

/// Whether the process's own program (mapped at `base`) is the supported game, as Vodka Continued's Native
/// renderer starts it: the game's exe with two sections of the port's behind the game's own, the first of
/// which (`.pcdata`) tells what the exe was before. Nothing of the game has moved.
#[cfg(any(feature = "native-renderer", test))]
unsafe fn program_is_the_game(base: usize) -> bool {
    const SECTION: usize = 40;
    let word = |at: usize| (at as *const u32).read_unaligned();
    let half = |at: usize| usize::from((at as *const u16).read_unaligned());
    if base == 0 || half(base) != 0x5A4D {
        return false;
    }
    let nt = word(base + 0x3C) as usize;
    if nt >= 0x800 || word(base + nt) != 0x4550 || word(base + nt + 8) != BUILD_TIME_STAMP {
        return false;
    }
    let nt = base + nt;
    let (count, size, table) = (half(nt + 6), word(nt + 24 + 56) as usize, nt + 24 + half(nt + 20));
    if table + count * SECTION > base + 0x1000 {
        return false;
    }
    let rows = (0..count).map(|i| table + i * SECTION);
    let Some(row) = rows.into_iter().find(|&row| (row as *const [u8; 8]).read_unaligned() == *b".pcdata\0") else { return false };
    // What the port keeps there: a mark, the exe's hash (32 bytes), its address (8), its size and its entry point.
    let at = word(row + 12) as usize;
    at >= BUILD_IMAGE_SIZE as usize
        && at + 72 <= size
        && ((base + at) as *const [u8; 8]).read_unaligned() == *b"HUSTLER2"
        && word(base + at + 48) == BUILD_IMAGE_SIZE
        && word(base + at + 52) as usize == BUILD_ENTRY
}

unsafe fn write_code(at: usize, bytes: &[u8; JUMP]) -> bool {
    const PAGE_EXECUTE_READWRITE: u32 = 0x40;
    let mut old = 0;
    if VirtualProtect(at as *mut c_void, JUMP, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
        return false;
    }
    (at as *mut [u8; JUMP]).write_unaligned(*bytes);
    let mut ignored = 0;
    VirtualProtect(at as *mut c_void, JUMP, old, &mut ignored);
    FlushInstructionCache(usize::MAX, at as *const c_void, JUMP);
    true
}

/// Windows loaded a DLL. The game's image: get in front of its entry point.
unsafe extern "system" fn dll_loaded(reason: u32, data: *const DllLoaded, _context: *mut c_void) {
    const LOADED: u32 = 1;
    if reason != LOADED || data.is_null() {
        return;
    }
    let (base, size) = ((*data).base, (*data).size);
    if supported(base, size) {
        get_in_front(base);
    } else if another_build(base, size) {
        page_says_off();
    }
}

/// Switches the port's keys off and puts a jump to [`entry_stub`] on the entry point of the game at `base`. Once.
unsafe fn get_in_front(base: usize) {
    if GAME.compare_exchange(0, base, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return;
    }
    let entry = base + BUILD_ENTRY;
    (&raw mut ENTRY_BYTES).write((entry as *const [u8; JUMP]).read_unaligned());
    ENTRY.store(entry, Ordering::Release);
    // Our keys first: without them the port keeps its own, so there is always one keyboard.
    if !port_keys_off() {
        return;
    }
    let mut jump = [0u8; JUMP];
    jump[..6].copy_from_slice(&[0xFF, 0x25, 0, 0, 0, 0]);
    jump[6..].copy_from_slice(&(entry_stub as *const () as usize as u64).to_le_bytes());
    if !write_code(entry, &jump) {
        settings_back();
    }
}

/// In front of the game's entry point: starts the runtime, then goes on into the game with every
/// argument as it was.
#[unsafe(naked)]
unsafe extern "system" fn entry_stub() {
    core::arch::naked_asm!(
        "push rcx",
        "push rdx",
        "push r8",
        "push r9",
        "sub rsp, 0x28",
        "call {start}",
        "add rsp, 0x28",
        "pop r9",
        "pop r8",
        "pop rdx",
        "pop rcx",
        "jmp qword ptr [rip + {entry}]",
        start = sym at_entry,
        entry = sym ENTRY,
    )
}

unsafe extern "system" fn at_entry() {
    write_code(ENTRY.load(Ordering::Acquire), &*(&raw const ENTRY_BYTES));
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    settings_back();
    core::ptr::write_volatile(&raw mut TRUEKEYS_IMPORT_DIR, BUILD_IMPORT_DIR);
    truekeys_start(GAME.load(Ordering::Acquire));
}

/// For the test that starts the mod on the game's image without running the game: what the first
/// button picture does in the game. Never in a release.
#[cfg(feature = "port-mod-check")]
#[no_mangle]
pub extern "system" fn refinedvi_check_controls() {
    crate::start_controls();
}

/// The DLL's entry point (build.rs: `/ENTRY`).
#[no_mangle]
pub unsafe extern "system" fn refinedvi_dll_main(module: *mut c_void, reason: u32, _reserved: *mut c_void) -> i32 {
    const DLL_PROCESS_ATTACH: u32 = 1;
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(module);
        if find_folder(module) {
            #[cfg(feature = "native-renderer")]
            {
                let program = GetModuleHandleW(core::ptr::null()) as usize;
                if program_is_the_game(program) {
                    get_in_front(program);
                    return 1;
                }
            }
            let mut cookie = core::ptr::null_mut();
            LdrRegisterDllNotification(0, dll_loaded, core::ptr::null_mut(), &mut cookie);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder_of(path: &str) -> Option<String> {
        let mut buf = [0u16; MAX_PATH_UNITS];
        let mut len = 0;
        for c in path.encode_utf16() {
            buf[len] = c;
            len += 1;
        }
        own_folder(&mut buf, len).map(|n| String::from_utf16(&buf[..n]).unwrap())
    }

    #[test]
    fn the_folder_has_the_mods_name() {
        assert_eq!(folder_of(r"D:\Port 1.0\mods\RefinedVI.dll").as_deref(), Some(r"D:\Port 1.0\mods\RefinedVI\"));
        assert_eq!(folder_of(r"D:\Pört\mods\RefinedVI.asi").as_deref(), Some(r"D:\Pört\mods\RefinedVI\"));
        assert_eq!(folder_of(r"D:\a.b\mods\RefinedVI").as_deref(), Some(r"D:\a.b\mods\RefinedVI\"));
        assert_eq!(folder_of("RefinedVI.dll"), None);
        assert_eq!(folder_of(r"D:\mods\.dll"), None);
    }

    #[test]
    fn a_setting_goes_back_to_what_it_was() {
        let wide = |text: &str| {
            let mut buf = [0u16; MAX_PATH_UNITS];
            assert!(put(&mut buf, 0, text));
            buf
        };
        let now = |name: &str| std::env::var(name).ok();
        // SAFETY: variables of this test only.
        unsafe {
            // It was set.
            let mut s = Setting::new("REFINEDVI_TEST_SET");
            assert!(SetEnvironmentVariableW(wide(s.name).as_ptr(), wide(r"D:\Port 1.0\my keys.ini").as_ptr()) != 0);
            s.put_back();
            assert_eq!(now(s.name).as_deref(), Some(r"D:\Port 1.0\my keys.ini"), "never changed: left alone");
            assert!(s.set(&wide("ours")));
            assert_eq!(now(s.name).as_deref(), Some("ours"));
            s.put_back();
            assert_eq!(now(s.name).as_deref(), Some(r"D:\Port 1.0\my keys.ini"));
            // It was not.
            let mut s = Setting::new("REFINEDVI_TEST_UNSET");
            assert!(s.set(&wide("ours")));
            assert_eq!(now(s.name).as_deref(), Some("ours"));
            s.put_back();
            assert_eq!(now(s.name), None);
            // Too long to keep: nothing changes.
            let mut s = Setting::new("REFINEDVI_TEST_LONG");
            let long: Vec<u16> = std::iter::repeat_n(u16::from(b'x'), MAX_PATH_UNITS).chain([0]).collect();
            assert!(SetEnvironmentVariableW(wide(s.name).as_ptr(), long.as_ptr()) != 0);
            assert!(!s.set(&wide("ours")));
            s.put_back();
            assert_eq!(now(s.name).map(|v| v.len()), Some(MAX_PATH_UNITS));
        }
    }

    #[test]
    fn another_build_of_the_game_is_known_by_its_size_and_no_entry_point() {
        let image = |stamp: u32, entry: u32| {
            let mut m = vec![0u8; 0x200];
            m[..2].copy_from_slice(b"MZ");
            m[0x3C] = 0x80;
            m[0x80..0x84].copy_from_slice(b"PE\0\0");
            m[0x88..0x8C].copy_from_slice(&stamp.to_le_bytes());
            m[0x80 + 40..0x80 + 44].copy_from_slice(&entry.to_le_bytes());
            m
        };
        let newer = image(BUILD_TIME_STAMP + 1, 0);
        let driver = image(1, 0x1000);
        // SAFETY: the headers are all that is read of an image.
        unsafe {
            assert!(another_build(newer.as_ptr() as usize, BUILD_IMAGE_SIZE + 0x10_0000));
            assert!(!supported(newer.as_ptr() as usize, BUILD_IMAGE_SIZE + 0x10_0000));
            assert!(!another_build(newer.as_ptr() as usize, 0xF_4000), "one of the small libraries the port maps the same way");
            assert!(!another_build(driver.as_ptr() as usize, 0x0800_0000), "a big library with an entry point");
        }
    }

    #[test]
    fn the_page_says_off_for_a_game_it_does_not_know() {
        let old = truekeys_controls::keys_file::page("1.2.3");
        let mut new = vec![0u8; MAX_PAGE];
        let len = page_when_off(old.as_bytes(), &mut new).unwrap();
        let off = String::from_utf8(new[..len].to_vec()).unwrap();
        // The mod's own note, not a key's; the two lines about the menus are gone; the rest is as it was.
        let gone: Vec<&str> = old.lines().filter(|l| !off.lines().any(|o| o == *l)).collect();
        assert_eq!(gone.iter().map(|l| l.split('=').next().unwrap()).collect::<Vec<_>>(), ["about", "menu_keys", "esc_back"], "{gone:?}");
        assert_eq!(off.lines().find(|l| l.starts_with("about=")), core::str::from_utf8(OFF_ABOUT).ok());
        assert_eq!(off.lines().count() + 2, old.lines().count());
        // The next start changes nothing, and a file too long for the space is left alone.
        let mut again = vec![0u8; MAX_PAGE];
        assert_eq!(page_when_off(off.as_bytes(), &mut again), Some(len));
        assert_eq!(new[..len], again[..len]);
        assert_eq!(page_when_off(old.as_bytes(), &mut again[..100]), None);
        assert!(old.len() < MAX_PAGE / 2);
    }

    #[test]
    fn the_native_renderers_program_is_known_by_what_the_port_keeps_in_it() {
        // A made-up image of the right size (its pages are only taken when they are written).
        const SIZE: usize = BUILD_IMAGE_SIZE as usize + 0x2_0000;
        const DATA: usize = BUILD_IMAGE_SIZE as usize + 0x1000;
        let program = |stamp: u32, section: &[u8; 8], mark: &[u8; 8], entry: u32| {
            let mut m = vec![0u8; SIZE];
            let nt = 0x100;
            let table = nt + 24 + 0xF0;
            let mut set = |at: usize, bytes: &[u8]| m[at..at + bytes.len()].copy_from_slice(bytes);
            set(0, b"MZ");
            set(0x3C, &(nt as u32).to_le_bytes());
            set(nt, b"PE\0\0");
            set(nt + 6, &3u16.to_le_bytes());
            set(nt + 8, &stamp.to_le_bytes());
            set(nt + 20, &0xF0u16.to_le_bytes());
            set(nt + 24 + 56, &(SIZE as u32).to_le_bytes());
            set(table, b".text\0\0\0");
            set(table + 40, section);
            set(table + 52, &(DATA as u32).to_le_bytes());
            set(table + 80, b".pctext\0");
            set(DATA, mark);
            set(DATA + 48, &BUILD_IMAGE_SIZE.to_le_bytes());
            set(DATA + 52, &entry.to_le_bytes());
            m
        };
        let (data, mark, entry) = (b".pcdata\0", b"HUSTLER2", BUILD_ENTRY as u32);
        // SAFETY: each image is as big as its header says.
        let game = |m: &[u8]| unsafe { program_is_the_game(m.as_ptr() as usize) };
        assert!(game(&program(BUILD_TIME_STAMP, data, mark, entry)));
        assert!(!game(&program(BUILD_TIME_STAMP + 1, data, mark, entry)), "another build of the game");
        assert!(!game(&program(BUILD_TIME_STAMP, b".rdata\0\0", mark, entry)), "nothing of the port's in it");
        assert!(!game(&program(BUILD_TIME_STAMP, data, b"HUSTLER3", entry)), "kept in another way");
        assert!(!game(&program(BUILD_TIME_STAMP, data, mark, entry + 1)), "made from another exe");
        // SAFETY: this test's own program, which Windows has mapped.
        assert!(!unsafe { program_is_the_game(0) });
    }

    #[test]
    fn the_ports_file_reads_as_off() {
        // The port only skips what follows a `#`.
        for line in OFF_TEXT.lines() {
            assert!(line == "Enabled = 0" || line.starts_with('#'), "{line}");
        }
    }
}

//! RefinedVI's key file, `RefinedVI.ini`: one line for each action, `jump=Space`, under names a player
//! understands and in the form Manage Mods' settings page reads. [`config_text`] turns it into
//! TrueKeys' own format with the template `config/refinedvi.tpl` (its header explains the marks), so
//! everything behind it is TrueKeys as it is.
//!
//! Actions the game only takes from a key of its own ([native]) keep the player's key there. With a
//! second key they go on a slot, a key no keyboard has, that both keys press. So does an action on the
//! mouse wheel, which the game's own keyboard table doesn't have.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt::Write as _;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::config::{is_spare, key_code, key_name, WHEEL_UP};

pub const FILE: &str = "RefinedVI.ini";
/// The file a new player gets: every action with its default key.
pub const DEFAULT: &str = include_str!("../../../config/RefinedVI.ini");
const TEMPLATE: &str = include_str!("../../../config/refinedvi.tpl");

/// The slots (config.rs KEYS); Slot1 is the template's own, and one is [`NOBODYS`].
const SLOTS: core::ops::RangeInclusive<usize> = 2..=21;
/// The game's key for an action that has none: nothing presses it. So every action of [native] has a key
/// from the start, whatever the player chooses, and a change while the game runs only writes other keys
/// into lists that are there already. Handing the game its own list back in the middle of play, or giving
/// it another one, is what crashed it (OwnList in lib.rs).
const NOBODYS: &str = "Slot17";
/// What the left stick does in a menu's list: GAME_MENU_STICK_UP and the other three.
const STICK: &str = "GAME_MENU_STICK_";

static ON: AtomicBool = AtomicBool::new(false);

/// The keys come from [`FILE`] instead of truekeys.ini (the port's mod, port_mod.rs).
pub fn enable() {
    ON.store(true, Ordering::Release);
}

pub fn on() -> bool {
    ON.load(Ordering::Acquire)
}

/// The slots an action can get, the first ones first.
fn free_slots() -> impl Iterator<Item = String> {
    SLOTS.map(|n| format!("Slot{n}")).filter(|s| s != NOBODYS)
}

/// The text of a key file. Notepad's "Unicode" and PowerShell's `>` write two bytes a letter.
pub fn decode(bytes: &[u8]) -> String {
    let wide = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| read([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        // Without the mark: names and keys are plain letters, so every other byte is 0.
        [a, 0, ..] if *a != 0 => wide(bytes, u16::from_le_bytes),
        [0, b, ..] if *b != 0 => wide(bytes, u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `name=value` lines, the last of a name counts; `;` and `#` start notes, [headings] are for reading.
fn settings(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else { continue };
        let name = name.trim().to_ascii_lowercase();
        let value = value.split(" ;").next().unwrap_or("").trim().to_string();
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(e) => e.1 = value,
            None => out.push((name, value)),
        }
    }
    out
}

/// Other ways to write a key: (as written, TrueKeys' name).
const WRITTEN: &[(&str, &str)] = &[
    ("shift", "LShift"),
    ("ctrl", "LCtrl"),
    ("control", "LCtrl"),
    ("alt", "LAlt"),
    ("leftshift", "LShift"),
    ("rightshift", "RShift"),
    ("leftctrl", "LCtrl"),
    ("rightctrl", "RCtrl"),
    ("leftalt", "LAlt"),
    ("rightalt", "RAlt"),
    ("lmb", "Mouse1"),
    ("leftmouse", "Mouse1"),
    ("rmb", "Mouse2"),
    ("rightmouse", "Mouse2"),
    ("mmb", "Mouse3"),
    ("middlemouse", "Mouse3"),
    ("mb4", "Mouse4"),
    ("mb5", "Mouse5"),
    ("return", "Enter"),
    ("bksp", "Backspace"),
    ("back", "Backspace"),
    ("spacebar", "Space"),
    ("caps", "CapsLock"),
    ("pgup", "PageUp"),
    ("pgdn", "PageDown"),
    ("ins", "Insert"),
    ("del", "Delete"),
    ("dot", "Period"),
    ("<", "Less"),
];

/// The other key of a pair that a plain "Shift", "Ctrl" or "Alt" means too.
const TWINS: [(&str, &str, &str); 3] = [("shift", "LShift", "RShift"), ("ctrl", "LCtrl", "RCtrl"), ("alt", "LAlt", "RAlt")];

/// A key as a player writes it, by TrueKeys' name. `Ok(None)`: no key.
fn written_key(text: &str) -> Result<Option<String>, ()> {
    let bare: String = text.chars().filter(|c| !c.is_whitespace() && *c != '_').collect::<String>().to_ascii_lowercase();
    if matches!(bare.as_str(), "" | "none" | "unbound" | "off") {
        return Ok(None);
    }
    let bare = bare.strip_prefix("numpad").map_or_else(|| bare.clone(), |n| format!("num{n}"));
    let name = WRITTEN.iter().find(|(w, _)| *w == bare).map_or(bare.as_str(), |(_, k)| k);
    // F13 to F24 and the slots are the mod's own go-betweens.
    let code = key_code(name).filter(|&c| !is_spare(c)).ok_or(())?;
    Ok(Some(key_name(code)))
}

/// How a line stands to what the key does anyway.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
enum Mark {
    /// On top of what the section's parent has for the key.
    #[default]
    Add,
    /// `!`: in place of all of that. The key's actions of [native] stay, as the game's own keys always
    /// count. (`-`, in place of what the parent's line for the same action gives, is [`Section::without`].)
    Only,
    /// `!!`: in place of those too.
    Alone,
}

struct Section {
    head: String,
    name: String,
    parent: Option<String>,
    keys: Vec<(String, Mark, Vec<String>)>,
    /// What the line of an action gives: (action, key, targets).
    lines: Vec<(String, String, Vec<String>)>,
    /// What a `-` line takes away from what the parents have for a key: (key, targets).
    without: Vec<(String, Vec<String>)>,
}

impl Section {
    fn new(head: &str, name: &str, parent: Option<String>) -> Self {
        Section { head: String::from(head), name: String::from(name), parent, keys: Vec::new(), lines: Vec::new(), without: Vec::new() }
    }

    fn add(&mut self, key: &str, mark: Mark, targets: Vec<String>) {
        let i = match self.keys.iter().position(|(k, ..)| k == key) {
            Some(i) => i,
            None => {
                self.keys.push((String::from(key), Mark::Add, Vec::new()));
                self.keys.len() - 1
            }
        };
        let e = &mut self.keys[i];
        if mark > e.1 {
            e.1 = mark;
        }
        for t in targets {
            if !e.2.contains(&t) {
                e.2.push(t);
            }
        }
    }
}

struct Keys<'a> {
    user: &'a [(String, String)],
    stock: &'a [(String, String)],
    /// (action, its slot).
    slots: Vec<(String, String)>,
    notes: Vec<String>,
}

impl Keys<'_> {
    fn stock(&self, name: &str) -> Option<&str> {
        self.stock.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// What the player wrote for `name`, else the default.
    fn text(&self, name: &str) -> &str {
        let own = self.user.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
        own.or_else(|| self.stock(name)).unwrap_or("")
    }

    /// The key for `name`: the player's, or the default when that can't be read.
    fn key(&mut self, name: &str) -> Option<String> {
        let key = self.chosen(name);
        // The pause menu always has one: without it there is no way to the settings, nor out of the game.
        if key.is_none() && name == "pause" && self.chosen("pause_2").is_none() {
            return Some(String::from("Esc"));
        }
        key
    }

    fn chosen(&mut self, name: &str) -> Option<String> {
        let text = self.text(name).to_string();
        match written_key(&text) {
            Ok(k) => k,
            Err(()) => {
                let stock = self.stock(name).unwrap_or("").to_string();
                let note = format!("{name}: no key is called \"{text}\", using {stock}");
                if !self.notes.contains(&note) {
                    self.notes.push(note);
                }
                written_key(&stock).unwrap_or(None)
            }
        }
    }

    /// The second key for `name`, where the file has a line for one.
    fn second(&mut self, name: &str) -> Option<String> {
        let name = format!("{name}_2");
        self.stock(&name).is_some().then(|| self.key(&name)).flatten()
    }

    /// The key the game itself has for an action of [native]: its slot, the only key the player gave it,
    /// or [`NOBODYS`].
    fn native(&mut self, name: &str) -> String {
        if let Some((_, slot)) = self.slots.iter().find(|(n, _)| n == name) {
            return slot.clone();
        }
        self.key(name).or_else(|| self.second(name)).unwrap_or_else(|| String::from(NOBODYS))
    }

    /// The key for what `arrow` does though it has no setting (`~` in the template): the arrow itself, unless the
    /// player has something else on it. Then the key which that took by default, so that somebody who walks with the
    /// arrow keys has these things on W, A, S and D. None: that key has another job there.
    fn aside(&mut self, drive: bool, arrow: &str) -> Option<String> {
        let names = settings_of(drive);
        let stock = |k: &Self, name: &str| k.stock(name).and_then(|t| written_key(t).ok().flatten());
        let taker = names.iter().find(|n| self.key(n).as_deref() == Some(arrow) && stock(self, n).as_deref() != Some(arrow));
        let Some(taker) = taker else { return Some(String::from(arrow)) };
        stock(self, taker).filter(|own| !names.iter().any(|n| self.key(n).as_ref() == Some(own)))
    }

    fn switch(&mut self, name: &str) -> bool {
        matches!(self.text(name).to_ascii_lowercase().as_str(), "1" | "on" | "yes" | "true")
    }

    /// The value of a setting that isn't a key, in TrueKeys' words.
    fn value(&mut self, name: &str) -> String {
        let text = self.text(name).to_ascii_lowercase();
        let range = match name {
            "mouse_speed" => Some((0.1, 10.0)),
            "aiming_speed" | "driving_speed" => Some((0.1, 3.0)),
            _ => None,
        };
        if let Some((least, most)) = range {
            let read = |t: &str| t.replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(least, most));
            let v = read(&text).unwrap_or_else(|| {
                self.notes.push(format!("{name}: \"{text}\" is no number, using the default"));
                self.stock(name).and_then(read).unwrap_or(1.0)
            });
            return format!("{v:.3}");
        }
        match name {
            "camera_behind_vehicle" => match text.as_str() {
                "never" | "off" | "0" => "off",
                "always" | "on" | "1" => "on",
                _ => "auto",
            }
            .to_string(),
            "log" => String::from(if self.switch(name) { "on" } else { "off" }),
            _ => String::from(if self.switch(name) { "true" } else { "false" }),
        }
    }
}

/// The player's file brought up to this version: the stock file, with its notes and new actions, and
/// every value the player has. None when nothing is missing in it, or when it can't be read at all:
/// that file stays as it is.
pub fn updated(text: &str) -> Option<String> {
    let (user, stock) = (settings(text), settings(DEFAULT));
    let known = stock.iter().filter(|(n, _)| user.iter().any(|(u, _)| u == n)).count();
    if known == stock.len() || (known == 0 && text.contains(['\0', '\u{FFFD}'])) {
        return None;
    }
    let mut out = String::new();
    for line in DEFAULT.lines() {
        let own = line.split_once('=').filter(|_| !line.starts_with(';')).and_then(|(n, _)| user.iter().find(|(u, _)| u == n));
        match own {
            Some((n, v)) => {
                let _ = writeln!(out, "{n}={v}");
            }
            None => {
                let _ = writeln!(out, "{line}");
            }
        }
    }
    Some(out)
}

/// The settings that count on foot, or at the wheel and in the air: the file has them in groups.
fn settings_of(drive: bool) -> Vec<&'static str> {
    let groups: &[&str] = if drive { &["[Driving]", "[Flying]"] } else { &["[On foot]", "[Prompts]", "[Fighting]"] };
    let mut names = Vec::new();
    let mut on = false;
    for line in DEFAULT.lines() {
        if line.starts_with('[') {
            on = groups.contains(&line) || line == "[Phone and map]";
        } else if let Some((name, _)) = line.split_once('=').filter(|_| on && !line.starts_with(';')) {
            names.push(name);
        }
    }
    names
}

/// `jump_2` -> "Jump (second key)", as a page shows it.
fn shown_name(name: &str) -> String {
    let (name, second) = name.strip_suffix("_2").map_or((name, false), |n| (n, true));
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        out.push(if c == '_' { ' ' } else if i == 0 { c.to_ascii_uppercase() } else { c });
    }
    if second {
        out.push_str(" (second key)");
    }
    out
}

/// Whether a line of the file is a key (and not a number or a switch).
fn is_key(name: &str) -> bool {
    !matches!(name, "esc_goes_back" | "mouse_speed" | "aiming_speed" | "driving_speed" | "invert_up_and_down" | "camera_behind_vehicle" | "log")
        && !matches!(name, "store_in_pause_menu" | "help_in_pause_menu")
}

pub const PAGE_FILE: &str = "modsettings.ini";

/// What Manage Mods' settings page needs to know of this mod: who it is, and its keys with their names,
/// notes and defaults, in the file's order.
pub fn page(version: &str) -> String {
    let spare = (13..=24).map(|n| format!("F{n}")).collect::<Vec<_>>().join(", ");
    let mut out = format!(
        "; RefinedVI writes this file at every start. Manage Mods reads it for the page in the pause menu.\n\
         [mod]\nname=RefinedVI\nversion={version}\nabout=Your own keys, and menus that work with the mouse.\nlink=github.com/jazzuui/RefinedVI\nfile={FILE}\nlive=1\n\
         ; a line of its own in the pause menu, which opens its keys (Manage Mods 3.10.0 and newer)\npause_menu=Keybinds\n\
         ; its keys are the game's controls: any key will do, Tab, Shift and the mouse buttons too,\n\
         ; and one key may do several things, each where it applies\nkeys=all\nkeys_shared=1\n\
         ; keys no keyboard has, which the mod presses itself\nkeys_refused={spare}\n\
         ; which of its settings are a menu's keys (by the controller's buttons), and the one that makes Esc go back\n\
         menu_keys=A menu_confirm menu_confirm_2, B menu_back menu_back_2, X menu_option menu_option_2, Y menu_extra, \
         LB menu_previous_tab, RB menu_next_tab, Menu pause pause_2\n\
         esc_back=esc_goes_back\n"
    );
    let mut note = "";
    for line in DEFAULT.lines() {
        if let Some(n) = line.strip_prefix("; ") {
            note = n;
        } else if let Some((name, stock)) = line.split_once('=') {
            if is_key(name) {
                // A second key has no note of its own: its action's stands above it.
                let _ = write!(out, "\n[key]\nid={name}\nname={}\nabout={note}\ndefault={}\n", shown_name(name), if stock == "none" { "" } else { stock });
            }
        } else {
            note = "";
        }
    }
    out
}

/// `{name}` -> name.
fn named(word: &str) -> Option<&str> {
    word.strip_prefix('{')?.strip_suffix('}')
}

fn parent_of(sections: &[Section], s: &Section) -> Option<usize> {
    s.parent.as_deref().and_then(|p| sections.iter().position(|o| o.name == p))
}

/// What the parents of the section `at` have on `key` from their own lines for `action`.
fn inherited(sections: &[Section], at: usize, action: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut up = parent_of(sections, &sections[at]);
    while let Some(p) = up {
        for (_, _, t) in sections[p].lines.iter().filter(|(a, k, _)| a == action && k == key) {
            out.extend(t.iter().cloned());
        }
        up = parent_of(sections, &sections[p]);
    }
    out
}

/// What `key` does in the section `at` with what its parents have for it.
fn effective(sections: &[Section], at: usize, key: &str) -> Option<Vec<String>> {
    let s = &sections[at];
    let own = s.keys.iter().find(|(k, ..)| k == key);
    match own {
        Some((_, mark, t)) if *mark != Mark::Add => Some(t.clone()),
        _ => {
            let mut all = parent_of(sections, s).and_then(|p| effective(sections, p, key));
            if let Some(all) = all.as_mut() {
                all.retain(|t| !s.without.iter().any(|(k, gone)| k == key && gone.contains(t)));
            }
            if let Some((_, _, t)) = own {
                let all = all.get_or_insert_with(Vec::new);
                for t in t {
                    if !all.contains(t) {
                        all.push(t.clone());
                    }
                }
            }
            all
        }
    }
}

/// TrueKeys' configuration for the player's file `text`, and what couldn't be read in it.
pub fn config_text(text: &str) -> (String, Vec<String>) {
    from_template(text, TEMPLATE)
}

/// Test builds: the same with more lines at the template's end, or with a whole other template (its first line
/// says so).
#[cfg(feature = "look")]
pub fn config_text_and(text: &str, more: &str) -> (String, Vec<String>) {
    if more.starts_with("# whole") { from_template(text, more) } else { from_template(text, &format!("{TEMPLATE}\n{more}\n")) }
}

fn from_template(text: &str, template: &str) -> (String, Vec<String>) {
    let (user, stock) = (settings(text), settings(DEFAULT));
    let mut k = Keys { user: &user, stock: &stock, slots: Vec::new(), notes: Vec::new() };
    for (name, _) in &user {
        if !stock.iter().any(|(n, _)| n == name) {
            k.notes.push(format!("{name}: no action or setting has this name"));
        }
    }
    // Every action of [native] with two keys gets a slot first: other lines refer to it. So does one
    // without a key that another line presses (the landing gear is on the horn), one that is only on the
    // mouse wheel, which presses nothing in the game itself, the pause key where Esc goes back
    // instead (as the game's own key it would do both), and what is only on a parachute's brake.
    let mut both: Vec<(String, String, String)> = Vec::new(); // (slot, key, second key)
    let mut wheel: Vec<(String, String)> = Vec::new(); // (a way of the wheel, the slot it shares)
    let mut slots = free_slots();
    let goes_back = k.switch("esc_goes_back");
    let mut in_native = false;
    for line in template.lines() {
        if line.starts_with('[') {
            in_native = line == "[native]";
        }
        let Some(name) = line.split_once(" = ").and_then(|(l, _)| named(l)).filter(|_| in_native) else { continue };
        if k.slots.iter().any(|(n, _)| n == name) {
            continue;
        }
        let pressed = template.contains(&format!("key:{{{name}}}"));
        let first = k.key(name);
        let second = k.second(name).filter(|b| Some(b) != first.as_ref());
        let (keys, on_wheel) = match (first, second) {
            (Some(a), Some(b)) => (Some((a, b)), false),
            (Some(a), None) | (None, Some(a)) => {
                let on_wheel = key_code(&a).is_some_and(|c| c >= WHEEL_UP);
                // A parachute's brake does nothing else while it is down ([parachute]): not what the game itself has
                // on it either, the choice of the character.
                let brakes = matches!(name, "interact" | "take_cover") && ["turn_left_in_air", "turn_right_in_air"].iter().any(|b| k.key(b).as_ref() == Some(&a));
                if !on_wheel && !brakes && !(goes_back && name == "pause") {
                    continue;
                }
                (Some((a.clone(), a)), on_wheel)
            }
            (None, None) if pressed => (None, false),
            (None, None) => continue,
        };
        // Actions that only the same way of the wheel presses can do with one slot.
        let shares = on_wheel && !pressed;
        if let Some((_, slot)) = wheel.iter().find(|(way, _)| shares && keys.as_ref().is_some_and(|(a, _)| a == way)) {
            k.slots.push((String::from(name), slot.clone()));
            continue;
        }
        let Some(slot) = slots.next() else {
            k.notes.push(format!("{name}: too many actions have two keys, it has only the first"));
            continue;
        };
        if let Some((a, b)) = keys {
            if shares {
                wheel.push((a.clone(), slot.clone()));
            }
            both.push((slot.clone(), a, b));
        }
        k.slots.push((String::from(name), slot));
    }
    let mut out = String::new();
    let mut sections: Vec<Section> = Vec::new();
    let mut plain = true; // [options], [native], [mouse], [groups]: a line for a line
    for line in template.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(head) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let (name, parent) = match head.split_once(" : ") {
                Some((n, "-")) => (n, None),
                Some((n, p)) => (n, Some(String::from(p))),
                None => (head, (head != "common").then(|| String::from("common"))),
            };
            plain = matches!(name, "options" | "native" | "mouse" | "groups");
            if plain {
                let _ = writeln!(out, "[{name}]");
                if name == "options" {
                    // The key a prompt shows for a slot is the action's first one.
                    for (slot, first, _) in &both {
                        let _ = writeln!(out, "shown.{slot} = {first}");
                    }
                    if let Some(map) = k.key("map") {
                        let _ = writeln!(out, "shown.Slot1 = {map}");
                    }
                }
            } else {
                sections.push(Section::new(head, name, parent));
            }
            continue;
        }
        let line = match line.strip_prefix('?').and_then(|l| l.split_once(' ')) {
            Some((switch, rest)) if k.switch(switch) => rest,
            Some(_) => continue,
            None => line,
        };
        let moved;
        let line = match line.strip_prefix('~').and_then(|l| l.split_once(' ')) {
            Some((state, rest)) => {
                let Some((arrow, right)) = rest.split_once(" =") else { continue };
                let key = match k.aside(state == "drive", arrow) {
                    Some(key) => key,
                    // The game's lists stay the same whatever the keys.
                    None if plain => String::from(NOBODYS),
                    None => continue,
                };
                moved = format!("{key} ={right}");
                moved.as_str()
            }
            None => line,
        };
        let (instead, line) = line.strip_prefix('-').map_or((false, line), |l| (true, l));
        let (mark, line) = match line.strip_prefix("!!") {
            Some(l) => (Mark::Alone, l),
            None => line.strip_prefix('!').map_or((Mark::Add, line), |l| (Mark::Only, l)),
        };
        let Some((left, right)) = line.split_once(" =") else { continue };
        let right = right.trim();
        if plain {
            let left = named(left).map_or_else(|| String::from(left), |name| k.native(name));
            let right = match (named(right), right.strip_prefix('=')) {
                (Some(name), _) => k.key(name).unwrap_or_default(),
                (_, Some(name)) => k.value(name),
                _ => String::from(right),
            };
            // An arrow key has the menus' own way already (GAME_MENU_LEFT). Where it walks as well, one press would
            // go two steps with the stick's beside it.
            if ["Up", "Down", "Left", "Right"].contains(&left.as_str()) && right.contains(STICK) {
                let (stick, rest): (Vec<&str>, Vec<&str>) = right.split_whitespace().partition(|w| w.starts_with(STICK));
                let _ = writeln!(out, "{NOBODYS} = {}\n{left} = {}", stick.join(" "), rest.join(" "));
                continue;
            }
            let _ = writeln!(out, "{left} = {right}");
            continue;
        }
        let key = match named(left) {
            Some(name) => k.key(name),
            None => Some(String::from(left)),
        };
        let Some(key) = key else { continue };
        let words = right.split_whitespace().count();
        let mut targets = Vec::new();
        for w in right.split_whitespace() {
            match w.find("key:{") {
                Some(i) => {
                    // A key that presses itself needs no line: the game has it already.
                    if let Some(n) = named(&w[i + 4..]).map(|n| k.native(n)).filter(|n| *n != key) {
                        targets.push(format!("{}key:{n}", &w[..i]));
                    }
                }
                None => targets.push(String::from(w)),
            }
        }
        // One that is to do nothing else keeps its line all the same: an arrow key that walks, in a shop.
        if words != 0 && targets.is_empty() && mark != Mark::Alone {
            continue;
        }
        let action = named(left).unwrap_or("");
        if instead {
            let gone = inherited(&sections, sections.len() - 1, action, &key);
            if let Some(s) = sections.last_mut() {
                s.without.push((key.clone(), gone));
            }
        }
        if let Some(s) = sections.last_mut() {
            if !action.is_empty() {
                s.lines.push((String::from(action), key.clone(), targets.clone()));
            }
            s.add(&key, mark, targets);
        }
    }
    // The slots: in [common] and [menu], from where every state has them, and beside each line that
    // replaces its parent's. Layers ([aim], [radio] ...) lie over a state: what they name is theirs.
    for s in sections.iter_mut() {
        let root = s.name == "common" || s.name == "menu";
        for (slot, a, b) in &both {
            for key in [a, b] {
                let mark = s.keys.iter().find(|(k, ..)| k == key).map(|(_, m, _)| *m);
                if mark != Some(Mark::Alone) && (root || (s.parent.is_some() && mark == Some(Mark::Only))) {
                    s.add(key, Mark::Add, alloc::vec![format!("key:{slot}")]);
                }
            }
        }
    }
    // "Shift" is both Shift keys: the right one does what the left one does.
    let twins: Vec<(&str, &str)> = TWINS
        .iter()
        .filter(|(w, ..)| stock.iter().any(|(n, _)| k.text(n).eq_ignore_ascii_case(w)))
        .map(|&(_, l, r)| (l, r))
        .collect();
    for (left, right) in twins {
        let taken: Vec<bool> = sections.iter().map(|s| s.keys.iter().any(|(key, ..)| key == right)).collect();
        for (s, taken) in sections.iter_mut().zip(taken) {
            let root = s.name == "common" || s.name == "menu";
            let own = s.keys.iter().find(|(key, ..)| key == left).cloned();
            if taken || (own.is_none() && !root) {
                continue;
            }
            let (_, mark, mut t) = own.unwrap_or_default();
            t.push(format!("key:{left}"));
            s.add(right, mark, t);
            let gone: Vec<_> = s.without.iter().filter(|(key, _)| key == left).map(|(_, gone)| (String::from(right), gone.clone())).collect();
            s.without.extend(gone);
        }
    }
    for i in 0..sections.len() {
        let _ = writeln!(out, "[{}]", sections[i].head);
        for (key, ..) in &sections[i].keys {
            let targets = effective(&sections, i, key).unwrap_or_default();
            let _ = writeln!(out, "{key} = {}", targets.join(" "));
        }
    }
    (out, k.notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Target, What};

    fn read(text: &str) -> (Config, Vec<String>) {
        let (made, mut notes) = config_text(text);
        let (cfg, more) = Config::parse(&made);
        notes.extend(more);
        (cfg, notes)
    }

    fn code(name: &str) -> u16 {
        key_code(name).unwrap()
    }

    fn does(cfg: &Config, state: &str, aim: bool, key: &str) -> Vec<Target> {
        cfg.lookup(&cfg.chain(state, aim), code(key)).unwrap_or_default().to_vec()
    }

    /// The keys the mod presses for `key`, and the actions it sends.
    fn words(targets: &[Target]) -> Vec<String> {
        targets
            .iter()
            .map(|t| match &t.what {
                What::Key(c) => format!("key:{}", key_name(*c)),
                What::Action(n, _, v) => format!("{n}*{v}"),
                What::Layer(n) => format!("layer:{n}"),
                other => format!("{other:?}"),
            })
            .collect()
    }

    /// [`words`] without the slots: a slot is the game's own key for another action, which the game
    /// itself only listens to where that action can happen (as for a key natively on both).
    fn beside_slots(targets: &[Target]) -> Vec<String> {
        words(targets).into_iter().filter(|w| !w.starts_with("key:Slot")).collect()
    }

    /// Every key that ends up pressing the game's own key for `action` in `state`.
    fn keys_for(cfg: &Config, state: &str, action: &str) -> Vec<String> {
        let native = cfg.keybind.iter().find(|(a, _)| a == action).unwrap_or_else(|| panic!("{action} has no key")).1;
        let mut out = Vec::new();
        if !crate::config::is_spare(native) {
            out.push(key_name(native));
        }
        for key in cfg.keys() {
            let hit = cfg.lookup(&cfg.chain(state, false), key).unwrap_or_default().iter().any(|t| t.what == What::Key(native));
            if hit && key != native {
                out.push(key_name(key));
            }
        }
        out
    }

    #[test]
    fn the_stock_file_reads_without_a_note() {
        let (cfg, notes) = read(DEFAULT);
        assert_eq!(notes, Vec::<String>::new());
        assert_eq!(cfg.aim_key, Some(code("Mouse2")));
        assert!(!cfg.log && !cfg.vodka && !cfg.pressure_note);
        // An empty file is the stock one.
        assert_eq!(config_text("").0, config_text(DEFAULT).0);
    }

    #[test]
    fn every_action_truekeys_binds_has_a_key_here() {
        let names = |c: &Config| {
            let mut v: Vec<String> = c.keybind.iter().map(|(a, _)| a.clone()).collect();
            v.sort();
            v
        };
        let (theirs, _) = Config::parse(include_str!("../../../config/truekeys.ini"));
        let (ours, _) = read(DEFAULT);
        assert_eq!(names(&ours), names(&theirs));
    }

    #[test]
    fn the_players_keys_do_what_they_do_in_the_port() {
        let (cfg, _) = read(DEFAULT);
        for (state, action, keys) in [
            ("foot", "JUMP", &["Space", "X"][..]),
            ("foot", "SPRINT", &["LShift", "RShift"]),
            ("foot", "DUCK", &["LCtrl", "RCtrl"]),
            ("foot", "RELOAD", &["R"]),
            ("foot", "ENTER", &["F"]),
            ("foot", "COVER", &["Mouse5", "Q"]),
            ("foot", "OPEN_WHEEL_MENU", &["Tab"]),
            ("foot", "LOOK_BEHIND", &["Mouse3", "C"]),
            ("foot", "CONTEXT", &["Right", "E"]),
            ("foot", "SPECIAL_ABILITY", &["Mouse4", "CapsLock"]),
            ("foot", "PHONE", &["Up"]),
            ("foot", "MAP", &["V"]),
            ("foot", "FRONTEND_PAUSE", &["Esc", "P"]),
            ("foot", "ATTACK", &["Mouse1"]),
            ("foot", "AIM", &["Mouse2"]),
            ("foot", "QUICK_THROW", &["G"]),
            ("foot", "DETONATE", &["G"]),
            ("car", "VEH_HORN", &["Mouse5"]),
            ("car", "VEH_HANDBRAKE", &["Space"]),
            ("car", "VEH_EXIT", &["F"]),
            ("car", "VEH_HEADLIGHT_NEXT", &["H"]),
            ("car", "VEH_CAR_BRAKE", &["S"]),
            ("plane", "VEH_PLANE_YAW_LEFT", &["Q"]),
            ("plane", "VEH_PLANE_YAW_RIGHT", &["E"]),
            ("plane", "VEH_PLANE_THROTTLE_UP", &["W"]),
            ("menu", "FRONTEND_ACCEPT", &["Mouse1", "Enter", "LShift", "RShift"]),
            ("menu", "FRONTEND_CANCEL", &["Mouse2", "Backspace", "R"]),
            ("menu", "FRONTEND_X", &["Space", "X"]),
            ("menu", "FRONTEND_Y", &["F"]),
        ] {
            let mut want: Vec<String> = keys.iter().map(|k| String::from(*k)).collect();
            let mut have = keys_for(&cfg, state, action);
            want.sort();
            have.sort();
            assert_eq!(have, want, "{action} in {state}");
        }
        assert!(words(&does(&cfg, "foot", false, "W")).contains(&"MOVE_UD*-1".to_string()));
        assert!(words(&does(&cfg, "plane", false, "A")).contains(&"VEH_PLANE_ROLL_LR*-1".to_string()));
        assert!(words(&does(&cfg, "heli", false, "LShift")).contains(&"VEH_FLY_PITCH_UD*-1".to_string()));
        assert!(words(&does(&cfg, "motorbike", false, "LCtrl")).iter().any(|w| w.contains("LeftStick")));
    }

    #[test]
    fn a_key_with_another_job_in_a_state_does_only_that() {
        let (cfg, _) = read(DEFAULT);
        assert_eq!(words(&does(&cfg, "foot", true, "X")), ["key:F16"], "X while aiming is the shoulder, not the jump");
        assert_eq!(words(&does(&cfg, "foot", true, "V")), ["key:F19"], "V while aiming is the sight, not the map");
        assert_eq!(beside_slots(&does(&cfg, "car", false, "Q")), ["key:F15", "layer:radio"]);
        for (state, key) in [("plane", "Q"), ("heli", "E")] {
            assert!(beside_slots(&does(&cfg, state, false, key)).is_empty(), "{key} only turns in the {state}");
        }
        assert_eq!(beside_slots(&does(&cfg, "bicycle", false, "Q")), ["VEH_PUSHBIKE_REAR_BRAKE*1"]);
        assert_eq!(words(&does(&cfg, "plane", false, "G")), ["key:Mouse5"]);
        assert!(!words(&does(&cfg, "passenger", false, "A")).iter().any(|w| w.contains("TURN")));
        // The game's own keys count in every state, whatever else the key does there.
        for state in ["foot", "car", "motorbike", "boat", "heli", "plane", "passenger", "menu"] {
            for (action, key) in [("CONTEXT_A", "LShift"), ("CONTEXT_A", "Enter"), ("FRONTEND_ACCEPT", "LShift"), ("CONTEXT_X", "Space"), ("CONTEXT_B", "R"), ("CONTEXT", "E"), ("FRONTEND_PAUSE", "Esc")] {
                assert!(keys_for(&cfg, state, action).contains(&key.to_string()), "{key} for {action} in {state}");
            }
        }
        assert_eq!(keys_for(&cfg, "menu", "FRONTEND_PAUSE"), ["Esc", "P"]);
        assert!(!keys_for(&cfg, "menu", "FRONTEND_CANCEL").contains(&"Esc".to_string()));
        let (cfg, _) = read("esc_goes_back=1\n");
        assert!(keys_for(&cfg, "menu", "FRONTEND_CANCEL").contains(&"Esc".to_string()));
        assert_eq!(keys_for(&cfg, "menu", "FRONTEND_PAUSE"), ["P"]);
        assert!(keys_for(&cfg, "foot", "FRONTEND_PAUSE").contains(&"Esc".to_string()), "in the world it still opens the menu");
        // With one pause key too: as the game's own key it would go back and close the menu at once.
        for file in ["esc_goes_back=1\npause_2=none\n", "esc_goes_back=1\npause=none\npause_2=Esc\n", "esc_goes_back=1\npause_2=Esc\n"] {
            let (cfg, _) = read(file);
            assert!(keys_for(&cfg, "menu", "FRONTEND_CANCEL").contains(&"Esc".to_string()), "{file}");
            assert_eq!(keys_for(&cfg, "menu", "FRONTEND_PAUSE"), Vec::<String>::new(), "{file}");
            assert_eq!(keys_for(&cfg, "foot", "FRONTEND_PAUSE"), ["Esc"], "{file}");
        }
    }

    /// The template's lines from [native] to [mouse].
    fn native_part() -> &'static str {
        TEMPLATE.split("\n[native]\n").nth(1).unwrap().split("\n[mouse]\n").next().unwrap()
    }

    /// The game has no key for the mouse wheel: an action on the wheel alone is on a slot, like one with
    /// two keys.
    #[test]
    fn every_action_works_on_the_mouse_wheel_alone() {
        let mut names: Vec<(&str, &str)> = Vec::new(); // (name in the file, its first action)
        for (name, right) in native_part().lines().filter_map(|l| l.split_once(" = ")) {
            if let Some(name) = named(name).filter(|n| !names.iter().any(|(o, _)| o == n)) {
                names.push((name, right.split_whitespace().next().unwrap()));
            }
        }
        assert!(names.len() > 40, "{}", names.len());
        for (i, (name, action)) in names.into_iter().enumerate() {
            let way = ["WheelUp", "WheelDown"][i % 2];
            let (cfg, notes) = read(&format!("{name}={way}\n{name}_2=none\n"));
            assert!(notes.iter().all(|n| n.starts_with(&format!("{name}_2: no action"))), "{notes:?}");
            let slot = native_of(&cfg, action);
            assert!(crate::config::is_slot(slot) && slot != code(NOBODYS), "{name}");
            assert!(cfg.shown.contains(&(slot, code(way))), "{name}: the prompt");
            for state in ["foot", "car", "menu"] {
                assert!(does(&cfg, state, false, way).iter().any(|t| t.what == What::Key(slot)), "{name} in {state}");
            }
        }
        // Several on the same way of it: each where it applies, as on a key. The horn is the landing gear's
        // key too, so it has a slot of its own.
        let (cfg, _) = read("crouch=WheelDown\nphone=WheelDown\nhorn=WheelDown\n");
        assert_eq!(native_of(&cfg, "DUCK"), native_of(&cfg, "PHONE"));
        assert_ne!(native_of(&cfg, "DUCK"), native_of(&cfg, "VEH_HORN"));
        assert_eq!(words(&does(&cfg, "plane", false, "G")), [format!("key:{}", key_name(native_of(&cfg, "VEH_HORN")))]);
        assert!(does(&cfg, "foot", false, "WheelDown").iter().any(|t| matches!(t.what, What::Weapon(_))), "and the next weapon");
    }

    /// Where a state has another use for a key, only what it replaces goes; the key's other jobs stay.
    #[test]
    fn a_key_keeps_its_other_jobs_in_every_vehicle() {
        let (cfg, notes) = read("radio=Ctrl\nnext_station=Ctrl\naccelerate=Shift\n");
        assert!(notes.is_empty(), "{notes:?}");
        let stick = |w: &[String]| w.iter().any(|w| w.contains("LeftStick"));
        for state in ["car", "passenger", "motorbike", "bicycle", "boat"] {
            for key in ["LCtrl", "RCtrl"] {
                let w = words(&does(&cfg, state, false, key));
                assert!(w.contains(&"layer:radio".to_string()), "the radio in the {state}: {w:?}");
                assert_eq!(stick(&w), matches!(state, "motorbike" | "bicycle" | "boat"), "leaning in the {state}: {w:?}");
            }
        }
        for key in ["LShift", "RShift"] {
            let w = words(&does(&cfg, "car", false, key));
            assert!(w.iter().any(|w| w.starts_with("VEH_ACCELERATE")) && w.iter().any(|w| w.starts_with("VEH_ARTICULATED")) && !stick(&w), "{w:?}");
            let w = words(&does(&cfg, "bicycle", false, key));
            assert!(w.iter().any(|w| w.starts_with("VEH_PUSHBIKE_PEDAL")) && !w.iter().any(|w| w.starts_with("VEH_ACCELERATE")) && stick(&w), "{w:?}");
        }
        let (cfg, _) = read("talk_from_vehicle=A\n");
        for state in ["passenger", "boat"] {
            let w = words(&does(&cfg, state, false, "A"));
            assert!(w.contains(&"layer:talk".to_string()), "{state}: {w:?}");
            assert_eq!(w.iter().any(|w| w.contains("TURN")), state == "boat", "{state}: {w:?}");
        }
    }

    /// The accelerator's key moves through the list of a car shop, so its rev prompt has another one.
    #[test]
    fn a_car_shop_has_a_key_to_rev_the_engine() {
        for (file, key) in [("", Some("Tab")), ("menu_extra=J\n", Some("Tab")), ("menu_extra=none\n", Some("Tab")), ("menu_extra=Tab\n", None)] {
            assert_eq!(read(file).0.menu_extra_alias(), key.map(code), "{file}");
            assert!(does(&read(file).0, "menu", false, "Tab").iter().all(|t| t.what != What::Key(native_of(&read(file).0, "FRONTEND_Y"))), "{file}: not in menus");
        }
    }

    #[test]
    fn a_file_with_two_bytes_a_letter_reads_the_same() {
        let text = "; my keys\r\n[On foot]\r\njump=J\r\n";
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let with = |mark: &[u8], rest: &[u8]| [mark, rest].concat();
        for bytes in [
            text.as_bytes().to_vec(), with(&[0xEF, 0xBB, 0xBF], text.as_bytes()),
            with(&[0xFF, 0xFE], &little), little.clone(), with(&[0xFE, 0xFF], &big), big.clone(),
        ] {
            assert_eq!(settings(&decode(&bytes)), [("jump".to_string(), "J".to_string())], "{:?}", &bytes[..4]);
        }
        assert_eq!(decode(b""), "");
        // What can't be read stays as it is; a file that only has none of the names gets them.
        assert_eq!(updated(&String::from_utf8_lossy(&little)), None);
        assert_eq!(updated("\u{FFFD}\u{FFFD}="), None);
        assert!(updated("; nothing here yet\n").is_some() && updated("").is_some());
    }

    #[test]
    fn a_second_key_does_its_own_action_only() {
        let (cfg, notes) = read("jump=F\njump_2=X\nprompt_option_2=none\ninsult_2=none\n");
        assert!(notes.is_empty(), "{notes:?}");
        // F gets into cars natively. X must not.
        assert_eq!(beside_slots(&does(&cfg, "foot", false, "X")), Vec::<String>::new());
        assert_eq!(keys_for(&cfg, "foot", "JUMP"), ["F", "X"]);
        assert_eq!(keys_for(&cfg, "foot", "ENTER"), ["F"]);
        assert_eq!(cfg.shown.iter().find(|(s, _)| cfg.keybind.iter().any(|(a, k)| a == "JUMP" && k == s)).map(|&(_, k)| k), Some(code("F")));
        // Without a second key the game has the key itself.
        let (cfg, _) = read("jump_2=none\nprompt_option_2=none\n");
        assert_eq!(cfg.keybind.iter().find(|(a, _)| a == "JUMP").unwrap().1, code("Space"));
        // Only a second key: that one.
        let (cfg, _) = read("jump=none\njump_2=J\n");
        assert_eq!(cfg.keybind.iter().find(|(a, _)| a == "JUMP").unwrap().1, code("J"));
    }

    #[test]
    fn keys_read_as_players_write_them() {
        for (text, key) in [
            ("Shift", "LShift"), ("ctrl", "LCtrl"), ("RCtrl", "RCtrl"), ("Caps Lock", "CapsLock"), ("PageUp", "PageUp"), ("NumPad5", "Num5"),
            ("num7", "Num7"), ("LMB", "Mouse1"), ("mouse4", "Mouse4"), ("Return", "Enter"), ("w", "W"), ("7", "7"), ("F12", "F12"), ("wheelup", "WheelUp"),
            ("<", "Less"), ("less", "Less"), ("NumDecimal", "NumDecimal"), ("rbracket", "RBracket"), ("Grave", "Grave"),
        ] {
            assert_eq!(written_key(text), Ok(Some(String::from(key))), "{text}");
        }
        for text in ["", "none", "Off", "unbound"] {
            assert_eq!(written_key(text), Ok(None));
        }
        for text in ["Slot3", "F13", "f24", "nokey", "Q, W"] {
            assert_eq!(written_key(text), Err(()), "{text}");
        }
        let (cfg, notes) = read("horn=nokey\nhornn=G\n");
        assert_eq!(keys_for(&cfg, "car", "VEH_HORN"), ["Mouse5"], "the default stays");
        assert_eq!(notes.len(), 2, "{notes:?}");
    }

    #[test]
    fn no_key_takes_the_action_away_and_only_that() {
        let (cfg, notes) = read("horn=none\nradio=none\nmove_forward=none\n");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(keys_for(&cfg, "car", "VEH_HORN"), Vec::<String>::new());
        assert_ne!(native_of(&cfg, "VEH_HORN"), code("Mouse5"));
        assert!(beside_slots(&does(&cfg, "car", false, "Q")).is_empty());
        assert_eq!(keys_for(&cfg, "foot", "COVER").len(), 2);
    }

    /// The game's key of an action of [native].
    fn native_of(cfg: &Config, action: &str) -> u16 {
        cfg.keybind.iter().find(|(a, _)| a == action).unwrap_or_else(|| panic!("{action} is not in [native]")).1
    }

    #[test]
    fn what_another_line_presses_works_without_a_key_of_its_own() {
        // The landing gear is the horn's action in aircraft, the left mouse button confirms in menus.
        let (cfg, _) = read("horn=none\nmenu_confirm=none\nmenu_confirm_2=none\nweapon_wheel=none\nholster=J\n");
        for state in ["plane", "heli"] {
            assert_eq!(keys_for(&cfg, state, "VEH_HORN"), ["G"], "the landing gear in the {state}");
        }
        assert_eq!(keys_for(&cfg, "car", "VEH_HORN"), Vec::<String>::new());
        assert_eq!(keys_for(&cfg, "menu", "FRONTEND_ACCEPT"), ["Mouse1"]);
        assert_eq!(keys_for(&cfg, "foot", "OPEN_WHEEL_MENU"), ["J"]);
        // Only a second key: the mouse button presses that one's action too.
        let (cfg, _) = read("menu_back=none\n");
        assert_eq!(keys_for(&cfg, "menu", "FRONTEND_CANCEL"), ["Backspace", "Mouse2"]);
    }

    /// Q is the tab on the left, E the one on the right, and only in a menu that has tabs.
    #[test]
    fn the_tab_keys_are_tab_keys_only_where_there_are_tabs() {
        let (cfg, _) = read(DEFAULT);
        let tab = |w: &String| w == "key:F13" || w == "key:F21";
        for action in ["FRONTEND_LB", "GAME_MENU_TAB_LEFT", "GAME_MENU_TAB_LEFT_ALT"] {
            assert_eq!(native_of(&cfg, action), code("F13"), "{action}");
        }
        for action in ["FRONTEND_RB", "GAME_MENU_TAB_RIGHT", "GAME_MENU_TAB_RIGHT_ALT"] {
            assert_eq!(native_of(&cfg, action), code("F21"), "{action}");
        }
        for state in ["foot", "car", "motorbike", "bicycle", "boat", "heli", "plane", "passenger", "menu"] {
            for key in ["Q", "E"] {
                assert!(!words(&does(&cfg, state, false, key)).iter().any(tab), "{key} in {state}");
            }
        }
        // Cover and talking keep their keys.
        assert!(keys_for(&cfg, "foot", "COVER").contains(&"Q".to_string()));
        assert!(keys_for(&cfg, "foot", "CONTEXT").contains(&"E".to_string()));
        for state in ["menu", "foot"] {
            let tabs = cfg.with_layer(cfg.chain(state, false), "tabs");
            for (key, does) in [("Q", "key:F13"), ("E", "key:F21")] {
                assert_eq!(words(cfg.lookup(&tabs, code(key)).unwrap()), [does], "{key} over {state}");
            }
        }
        assert_eq!(cfg.shop_prev_tab_key(), code("Q"));
        // The player's own choice goes the same way.
        let (cfg, _) = read("menu_previous_tab=PageUp\nmenu_next_tab=none\n");
        let tabs = cfg.with_layer(cfg.chain("menu", false), "tabs");
        assert_eq!(words(cfg.lookup(&tabs, code("PageUp")).unwrap()), ["key:F13"]);
        assert!(!cfg.binds_in("tabs", code("E")) && !cfg.binds_in("tabs", code("Q")));
        assert_eq!(cfg.shop_prev_tab_key(), code("PageUp"));
    }

    /// Weapons | Items on top of the weapon wheel are tabs too.
    #[test]
    fn the_tab_keys_change_the_weapon_wheels_tabs() {
        let press = |cfg: &Config, key: &str| words(cfg.lookup(&cfg.with_wheel(cfg.chain("foot", false)), code(key)).unwrap());
        let (cfg, _) = read(DEFAULT);
        for key in ["Q", "E", "Mouse2"] {
            assert_eq!(press(&cfg, key), ["HUD_QUICK_SELECT_NEXT_WHEEL*1"], "{key}");
        }
        assert_eq!(press(&cfg, "WheelUp"), ["HUD_QUICK_SELECT_PREV_ITEM*1"]);
        assert_eq!(press(&cfg, "WheelDown"), ["HUD_QUICK_SELECT_NEXT_ITEM*1"]);
        let (cfg, _) = read("menu_previous_tab=PageUp\nmenu_next_tab=PageDown\n");
        for key in ["PageUp", "PageDown"] {
            assert_eq!(press(&cfg, key), ["HUD_QUICK_SELECT_NEXT_WHEEL*1"], "{key}");
        }
        assert!(!cfg.binds_in("wheel", code("Q")) && !cfg.binds_in("wheel", code("E")));
    }

    /// The game's pause button does nothing on Progress and the other pages beside the map.
    #[test]
    fn the_pause_key_goes_back_on_the_pages_beside_the_map() {
        let press = |cfg: &Config, key: &str| words(cfg.lookup(&cfg.with_layer(cfg.chain("menu", false), "map_pages"), code(key)).unwrap_or_default());
        let (cfg, _) = read(DEFAULT);
        let back = format!("key:{}", key_name(native_of(&cfg, "FRONTEND_CANCEL")));
        for key in ["Esc", "P"] {
            assert_eq!(press(&cfg, key), [back.clone()], "{key}");
            assert!(!words(&does(&cfg, "menu", false, key)).contains(&back), "{key} on every other page");
        }
        let (cfg, _) = read("pause=F12\npause_2=none\n");
        assert_eq!(press(&cfg, "F12"), [format!("key:{}", key_name(native_of(&cfg, "FRONTEND_CANCEL")))]);
        assert!(!cfg.binds_in("map_pages", code("Esc")) && !cfg.binds_in("map_pages", code("P")));
    }

    /// The Photo Studio has nothing on the pause button either, and its zoom is on both triggers.
    #[test]
    fn the_photo_studio_zooms_by_the_wheel_and_the_pause_key_leaves_it() {
        let press = |cfg: &Config, key: &str| words(cfg.lookup(&cfg.with_layer(cfg.chain("menu", false), "photo"), code(key)).unwrap_or_default());
        for (file, keys) in [(DEFAULT, ["Esc", "P"]), ("pause=F12\npause_2=F9\n", ["F12", "F9"])] {
            let (cfg, _) = read(file);
            for key in keys {
                assert_eq!(press(&cfg, key), [format!("key:{}", key_name(native_of(&cfg, "FRONTEND_CANCEL")))], "{key}");
            }
            for (way, action) in [("WheelUp", "GAME_MENU_TAB_RIGHT_SECONDARY"), ("WheelDown", "GAME_MENU_TAB_LEFT_SECONDARY")] {
                assert!(matches!(press(&cfg, way).as_slice(), [one] if one.contains(action)), "{way}: {:?}", press(&cfg, way));
            }
            // The camera walks by the walking keys and turns by the looking ones, as the player chose them.
            for (key, action) in [("W", "MOVE_UD"), ("S", "MOVE_UD"), ("A", "MOVE_LR"), ("D", "MOVE_LR"),
                                  ("I", "LOOK_UD"), ("K", "LOOK_UD"), ("J", "LOOK_LR"), ("L", "LOOK_LR")] {
                assert!(press(&cfg, key).iter().any(|t| t.contains(action)), "{key}: {:?}", press(&cfg, key));
            }
        }
        let (cfg, _) = read("move_forward=T\nlook_left=U\n");
        assert!(press(&cfg, "T").iter().any(|t| t.contains("MOVE_UD")) && press(&cfg, "U").iter().any(|t| t.contains("LOOK_LR")));
        assert!(!press(&cfg, "W").iter().any(|t| t.contains("MOVE_UD")) && !press(&cfg, "J").iter().any(|t| t.contains("LOOK_LR")));
    }

    /// "Exit Photo Studio?" and the game's other questions ask for a yes and a no, never for the pause button.
    #[test]
    fn the_pause_key_says_no_to_a_question() {
        for state in ["menu", "foot"] {
            let (cfg, notes) = read("pause=F12\n");
            assert!(notes.is_empty(), "{notes:?}");
            let chain = cfg.with_layer(cfg.chain(state, false), "question");
            let no = format!("key:{}", key_name(native_of(&cfg, "FEED_MESSAGE_BACK")));
            for key in ["F12", "P"] {
                assert_eq!(words(cfg.lookup(&chain, code(key)).unwrap()), [no.clone()], "{state}: {key}");
            }
            // The keys the question itself names, and in a menu the mouse's buttons.
            assert_eq!(native_of(&cfg, "FEED_MESSAGE_BACK"), native_of(&cfg, "FRONTEND_CANCEL"));
            assert_eq!(native_of(&cfg, "FEED_MESSAGE_ACCEPT"), native_of(&cfg, "FRONTEND_ACCEPT"));
        }
    }

    /// In a shop the arrow keys go through the row, as the keys that walk do, and not to the radio or a talk.
    #[test]
    fn the_arrow_keys_go_through_a_shops_row() {
        let (cfg, notes) = read(DEFAULT);
        assert!(notes.is_empty(), "{notes:?}");
        for state in ["foot", "car"] {
            let chain = cfg.with_layer(cfg.chain(state, false), "shop");
            assert_eq!(words(cfg.lookup(&chain, code("Left")).unwrap()), ["key:A"], "{state}");
            assert_eq!(words(cfg.lookup(&chain, code("Right")).unwrap()), ["key:D"], "{state}");
            // The others keep what they do there.
            for key in ["W", "E", "F", "Enter", "Backspace"] {
                assert_eq!(cfg.lookup(&chain, code(key)).map(|t| words(t)), cfg.lookup(&cfg.chain(state, false), code(key)).map(|t| words(t)), "{state}: {key}");
            }
        }
        // Whatever walks to the side is what the game has for the row, also a slot. An arrow key that walks is it already:
        // it does nothing else there, neither the radio nor a talk.
        for (file, pressed) in [("move_right=L\n", Some("L")), ("move_right=none\n", Some("Slot")), ("move_right=Right\n", None)] {
            let (cfg, notes) = read(file);
            assert!(notes.is_empty(), "{file} {notes:?}");
            let row = cfg.with_layer(cfg.chain("foot", false), "shop");
            let what = words(cfg.lookup(&row, code("Right")).unwrap());
            let native = key_name(native_of(&cfg, "SHOP_MENU_RIGHT"));
            assert_eq!(what, pressed.map(|_| format!("key:{native}")).into_iter().collect::<Vec<_>>(), "{file}");
            assert!(pressed.map_or(native == "Right", |p| native.starts_with(p)), "{file}: {native}");
        }
        let (cfg, _) = read("move_left=Left\nmove_right=Right\n");
        for key in ["Left", "Right"] {
            assert_eq!(words(cfg.lookup(&cfg.with_layer(cfg.chain("foot", false), "shop"), code(key)).unwrap()), [""; 0], "{key}");
            assert!(cfg.binds_in("shop", code(key)), "{key}");
        }
    }

    /// On a shop's page the mouse does what it does in the menus, and in a row of clothes the wheel goes to the sides.
    #[test]
    fn the_mouse_works_on_a_shops_page() {
        for (file, left) in [(DEFAULT, "A"), ("move_left=Left\nmove_right=Right\nmenu_back=B\nmenu_back_2=none\n", "Left")] {
            let (cfg, notes) = read(file);
            assert!(notes.is_empty(), "{notes:?}");
            for state in ["foot", "car"] {
                let shop = cfg.with_layer(cfg.chain(state, false), "shop");
                let list = cfg.with_layer(shop.clone(), "shop_page");
                let row = cfg.with_layer(list.clone(), "shop_row");
                let does = |chain: &[usize], key: &str| words(cfg.lookup(chain, code(key)).unwrap());
                let key = |action: &str| alloc::vec![format!("key:{}", key_name(native_of(&cfg, action)))];
                for chain in [&list, &row] {
                    assert_eq!([does(chain, "Mouse1"), does(chain, "Mouse2")], [key("GAME_MENU_ACCEPT"), key("GAME_MENU_CANCEL")], "{state}");
                }
                assert_eq!([does(&list, "WheelUp"), does(&list, "WheelDown")], [["key:Up"], ["key:Down"]], "{state}");
                assert_eq!([does(&row, "WheelUp"), does(&row, "WheelDown")], [key("SHOP_MENU_LEFT"), key("SHOP_MENU_RIGHT")], "{state}");
                assert_eq!(does(&row, "WheelUp"), [format!("key:{left}")], "{state}");
                // The arrows go through a rack as the walking keys do, and by themselves where the page knows them.
                let sides = cfg.with_layer(shop.clone(), "shop_sides");
                let own = if left == "Left" { alloc::vec![] } else { key("SHOP_MENU_LEFT") };
                assert_eq!([does(&shop, "Left"), does(&sides, "Left"), does(&sides, "Right")], [own, alloc::vec![], alloc::vec![]], "{state}");
                assert!(["Up", "Down"].iter().all(|k| does(&row, k).is_empty()), "{state}");
                // Without the pointer a click takes nothing: it is what it is in the world.
                for key in ["Mouse1", "Mouse2", "WheelUp", "WheelDown"] {
                    let words = |chain: &[usize]| cfg.lookup(chain, code(key)).map(words);
                    assert_eq!(words(&shop), words(&cfg.chain(state, false)), "{state} {key}");
                }
            }
        }
    }

    /// A player who walks and drives with the arrow keys doesn't drop the weapon or open the radio with every step: what
    /// the arrows do beside that is on the keys they don't walk with.
    #[test]
    fn the_arrow_keys_can_walk_and_drive() {
        let walk = "move_forward=Up\nmove_backward=Down\nmove_left=Left\nmove_right=Right\ninteract_2=none\nphone=T\nradar=Z\n";
        let drive = "accelerate=Up\nbrake=Down\nsteer_left=Left\nsteer_right=Right\nthrottle_up=Up\nthrottle_down=Down\nroll_left=Left\nroll_right=Right\nvertical_flight=U\n";
        let (stock, _) = read(DEFAULT);
        let (cfg, notes) = read(&format!("{walk}{drive}"));
        assert!(notes.is_empty(), "{notes:?}");
        for (action, before, now) in [("PHONE_RESPOND", "Up", "W"), ("DROP_WEAPON", "Down", "S"), ("ITEM_HAND_SWAP", "Left", "A"),
            ("ON_FOOT_RADIO_ON_OFF", "Left", "A"), ("VEH_ROOF", "Right", "D"), ("VEH_DRIVE_ASSIST", "Left", "A"),
            // In the menus they stay what they are, and the stick's way goes, or one press would go two steps.
            ("FRONTEND_LEFT", "Left", "Left"), ("GAME_MENU_UP", "Up", "Up"), ("GAME_MENU_STICK_UP", "W", NOBODYS),
            ("GAME_MENU_STICK_LEFT", "A", NOBODYS), ("FRONTEND_NAV_LEFT", "A", "Left"), ("SHOP_MENU_STICK_LEFT", "A", "Left")] {
            assert_eq!([native_of(&stock, action), native_of(&cfg, action)], [code(before), code(now)], "{action}");
        }
        for state in ["foot", "car"] {
            let radio = |cfg: &Config, key: &str| words(&does(cfg, state, false, key)).contains(&"layer:radio".into());
            assert_eq!([radio(&stock, "Left"), radio(&stock, "A"), radio(&cfg, "Left"), radio(&cfg, "A")], [true, false, false, true], "{state}");
        }
        // A key with another job doesn't get them too: then nothing has them.
        let (cfg, notes) = read(&format!("{walk}crouch=S\ndetonate=A\n"));
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!([native_of(&cfg, "DROP_WEAPON"), native_of(&cfg, "ITEM_HAND_SWAP"), native_of(&cfg, "PHONE_RESPOND")], [code(NOBODYS), code(NOBODYS), code("W")]);
        assert!(!cfg.keys().into_iter().any(|c| cfg.lookup(&cfg.chain("foot", false), c).is_some_and(|t| words(t).contains(&"layer:radio".into()))));
        // At the wheel they still steer with A and D, so nothing has moved there.
        assert_eq!([native_of(&cfg, "VEH_ROOF"), native_of(&cfg, "VEH_DRIVE_ASSIST")], [code("Right"), code("Left")]);
    }

    /// On foot E also opens the choice of the character and Q takes the other one: not while they brake a parachute.
    #[test]
    fn the_brakes_of_a_parachute_do_nothing_else() {
        let (cfg, notes) = read(DEFAULT);
        assert!(notes.is_empty(), "{notes:?}");
        let under = |cfg: &Config| cfg.with_layer(cfg.with_layer(cfg.chain("foot", false), "melee"), "parachute");
        let does = |cfg: &Config, key: &str| words(cfg.lookup(&under(cfg), code(key)).unwrap_or_default());
        assert_eq!([does(&cfg, "Q"), does(&cfg, "E")], [["PARACHUTE_BRAKE_LEFT*1"], ["PARACHUTE_BRAKE_RIGHT*1"]]);
        for key in ["Q", "E"] {
            assert!(cfg.brakes_parachute(code(key)), "{key}");
        }
        // The game isn't asked for any other key, and those keep what they do.
        for key in ["W", "A", "S", "D", "F", "Space", "LShift", "Mouse1", "Right", "Tab"] {
            assert!(!cfg.brakes_parachute(code(key)), "{key}");
        }
        for key in ["F", "LShift", "Mouse1", "Mouse2", "Right", "Tab", "C"] {
            let foot = cfg.with_layer(cfg.chain("foot", false), "melee");
            assert_eq!(does(&cfg, key), words(cfg.lookup(&foot, code(key)).unwrap_or_default()), "{key}");
        }
        // Also where E or Q is the only key of what it does on foot: the game itself then has none of it on that key.
        for (file, key, action) in [("interact_2=none\n", "E", "SHOW_SWITCH_CHARACTER"), ("take_cover_2=none\n", "Q", "SWITCH_CHARACTER"),
            ("turn_right_in_air=Z\ninteract=none\ninteract_2=Z\n", "Z", "SHOW_SWITCH_CHARACTER")] {
            let (cfg, notes) = read(file);
            assert!(notes.is_empty(), "{file} {notes:?}");
            assert!(crate::config::is_slot(native_of(&cfg, action)), "{file}");
            assert_eq!(keys_for(&cfg, "foot", action), [key], "{file}");
            assert!(does(&cfg, key).iter().all(|w| w.starts_with("PARACHUTE_BRAKE")) && does(&cfg, key).len() == 1, "{file} {:?}", does(&cfg, key));
        }
        let (cfg, _) = read("interact=H\ninteract_2=none\n");
        assert_eq!(native_of(&cfg, "SHOW_SWITCH_CHARACTER"), code("H"));
        // A player who turns an aircraft with the walking keys still turns the parachute with them.
        let (cfg, notes) = read("turn_left_in_air=A\nturn_right_in_air=none\n");
        assert!(notes.is_empty(), "{notes:?}");
        let a = does(&cfg, "A");
        assert!(a.contains(&"PARACHUTE_BRAKE_LEFT*1".into()) && a.contains(&"PARACHUTE_TURN_LEFT_ONLY*1".into()), "{a:?}");
        assert!(!cfg.brakes_parachute(code("E")) && !cfg.brakes_parachute(code("Q")));
    }

    #[test]
    fn the_pause_menu_always_has_a_key() {
        let (cfg, notes) = read("pause=none\npause_2=none\n");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(keys_for(&cfg, "foot", "FRONTEND_PAUSE"), ["Esc"]);
        let (cfg, _) = read("pause=none\n");
        assert_eq!(keys_for(&cfg, "foot", "FRONTEND_PAUSE"), ["P"]);
    }

    /// Whatever the player chooses, the game has a list for the same actions: a change in the middle of
    /// play never takes one away or gives a new one (lib.rs `rekey`), only its keys change.
    #[test]
    fn the_games_lists_stay_the_same_whatever_the_keys() {
        let actions = |c: &Config| c.keybind.iter().map(|(a, _)| a.clone()).collect::<Vec<_>>();
        // SPECIAL_ABILITY has a partner key as its second source: that must stay in every case too.
        let sources = |c: &Config| {
            let mut ability: Vec<u16> = c.keybind.iter().filter(|(a, _)| a == "SPECIAL_ABILITY").map(|&(_, k)| k).collect();
            ability.remove(0);
            ability
        };
        let stock = read(DEFAULT).0;
        assert_eq!(sources(&stock), [code("F14")]);
        let keys: Vec<String> = settings(DEFAULT).iter().filter(|(n, _)| is_key(n)).map(|(n, _)| n.clone()).collect();
        let every = |value: &str| keys.iter().map(|n| format!("{n}={value}\n")).collect::<String>();
        let mut files = alloc::vec![every("none"), every("F12"), every("Shift"), every("Left"), every("Down")];
        for name in keys.iter().filter(|n| !n.ends_with("_2")) {
            files.push(format!("{name}=none\n"));
            files.push(format!("{name}=none\n{name}_2=none\n"));
        }
        for file in files {
            let (cfg, _) = config_text(&file);
            let cfg = Config::parse(&cfg).0;
            assert_eq!(actions(&cfg), actions(&stock), "{}", &file[..file.len().min(60)]);
            assert_eq!(sources(&cfg), sources(&stock), "{}", &file[..file.len().min(60)]);
        }
    }

    #[test]
    fn there_is_a_slot_for_everything_that_can_need_one() {
        // Two different keys wherever there can be two, none where another line presses the action, and the
        // mouse wheel for all the others.
        let mut file = String::new();
        let mut n = 0;
        for (name, _) in settings(DEFAULT).iter().filter(|(n, _)| is_key(n)) {
            let key = match name.strip_suffix("_2") {
                Some(_) => "F2",
                None if settings(DEFAULT).iter().any(|(o, _)| *o == format!("{name}_2")) => "F1",
                None if TEMPLATE.contains(&format!("key:{{{name}}}")) => "none",
                None => ["WheelUp", "WheelDown"][n % 2],
            };
            n += 1;
            let _ = writeln!(file, "{name}={key}");
        }
        let (cfg, notes) = read(&file);
        assert!(n > 20 && notes.is_empty(), "{n} {notes:?}");
        let mut slots: Vec<u16> = cfg.keybind.iter().map(|&(_, k)| k).filter(|&k| crate::config::is_slot(k) && k != code("Slot1")).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), 19, "12 actions with two keys, the horn, the weapon wheel, the menu's extra key, the two that walk to a side and the mouse wheel's two ways");
        assert_eq!(slots.len(), free_slots().count(), "all there are");
        for action in ["VEH_HORN", "OPEN_WHEEL_MENU", "FRONTEND_X", "FRONTEND_PAUSE", "FRONTEND_Y", "DUCK", "PHONE"] {
            assert!(slots.contains(&native_of(&cfg, action)), "{action}");
        }
        assert!(!slots.contains(&code(NOBODYS)));
    }

    #[test]
    fn numbers_and_switches() {
        let (cfg, notes) = read("mouse_speed=2,5\naiming_speed=99\ninvert_up_and_down=1\ncamera_behind_vehicle=Never\nlog=1\n");
        assert!(notes.is_empty(), "{notes:?}");
        assert!((cfg.mouse.sensitivity - 2.5).abs() < 0.001 && (cfg.mouse.aim_sensitivity - 3.0).abs() < 0.001);
        assert!(cfg.mouse.invert_y && cfg.log);
        assert!(!cfg.mouse.pause_store && !cfg.mouse.pause_help, "Store and Help are left out unless the player wants them");
        let (cfg, _) = read("store_in_pause_menu=1\nhelp_in_pause_menu=on\n");
        assert!(cfg.mouse.pause_store && cfg.mouse.pause_help);
        let (cfg, notes) = read("mouse_speed=fast\n");
        assert!((cfg.mouse.sensitivity - 1.43).abs() < 0.001 && notes.len() == 1);
    }

    /// `cargo test -p truekeys-controls print_the_stock_keys -- --ignored --nocapture`: the finished table.
    #[test]
    #[ignore]
    fn print_the_stock_keys() {
        println!("{}", config_text("").0);
    }

    /// `... print_the_page -- --ignored --nocapture`: what Manage Mods gets.
    #[test]
    #[ignore]
    fn print_the_page() {
        println!("{}", page(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn an_update_keeps_the_players_keys() {
        assert_eq!(updated(DEFAULT), None);
        let old = "; my notes\n[On foot]\njump=J\nhorn = G\nlog=1\nsomething_gone=3\n";
        let new = updated(old).unwrap();
        let (was, is) = (settings(old), settings(&new));
        assert_eq!(is.len(), settings(DEFAULT).len());
        for name in ["jump", "horn", "log"] {
            let of = |s: &[(String, String)]| s.iter().find(|(n, _)| n == name).unwrap().1.clone();
            assert_eq!(of(&was), of(&is), "{name}");
        }
        assert_eq!(updated(&new), None, "once is enough");
        assert!(read(&new).1.is_empty());
        assert_eq!(new.lines().filter(|l| l.starts_with(';')).count(), DEFAULT.lines().filter(|l| l.starts_with(';')).count());
    }

    /// The words Manage Mods writes: each is read as that key, whatever it is for.
    #[test]
    fn the_settings_pages_words_are_understood() {
        let words = "Mouse1 Mouse2 Mouse3 Mouse4 Mouse5 WheelUp WheelDown Backspace Tab Enter Pause CapsLock Esc Space PageUp PageDown \
            End Home Left Up Right Down Insert Delete NumMul NumAdd NumSub NumDecimal NumDiv Shift Ctrl Alt Semicolon Equals Comma \
            Minus Period Slash Grave Less LBracket Backslash RBracket Quote";
        let mut all: Vec<String> = words.split_whitespace().map(String::from).collect();
        all.extend((0..=9).flat_map(|n| [format!("Num{n}"), format!("{n}")]));
        all.extend((b'A'..=b'Z').map(|c| String::from(char::from(c))));
        all.extend((1..=12).map(|n| format!("F{n}")));
        for w in &all {
            let key = written_key(w).unwrap_or_else(|()| panic!("{w}")).unwrap_or_else(|| panic!("{w} is no key"));
            let (cfg, notes) = read(&format!("jump={w}\njump_2=none\n"));
            assert!(notes.is_empty(), "{w}: {notes:?}");
            assert!(keys_for(&cfg, "foot", "JUMP").contains(&key), "{w}: {:?}", keys_for(&cfg, "foot", "JUMP"));
        }
        // The keys no keyboard has are refused, on the page and here.
        for n in 13..=24 {
            assert_eq!(written_key(&format!("F{n}")), Err(()));
        }
    }

    #[test]
    fn the_page_knows_which_settings_are_a_menus_keys() {
        let page = page("1.0.0");
        let line = |name: &str| page.lines().find_map(|l| l.strip_prefix(name)).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(line("keys_refused="), "F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24");
        assert_eq!([line("keys="), line("keys_shared="), line("live="), line("esc_back=")], ["all", "1", "1", "esc_goes_back"]);
        assert_eq!(line("pause_menu="), "Keybinds");
        let settings: Vec<String> = settings(DEFAULT).into_iter().map(|(n, _)| n).collect();
        for button in line("menu_keys=").split(',') {
            let mut words = button.split_whitespace();
            assert!(matches!(words.next(), Some("A" | "B" | "X" | "Y" | "LB" | "RB" | "Menu")), "{button}");
            for name in words {
                assert!(settings.iter().any(|s| s == name), "{name}");
            }
        }
        assert!(settings.iter().any(|s| s == "esc_goes_back"));
    }

    #[test]
    fn the_page_lists_every_key_with_its_name() {
        let page = page("1.0.0");
        let keys = settings(DEFAULT).iter().filter(|(n, _)| is_key(n)).count();
        assert_eq!(page.matches("\n[key]\n").count(), keys);
        for want in [
            "id=jump\nname=Jump\nabout=Jumps, climbs and vaults.\ndefault=Space\n",
            "id=jump_2\nname=Jump (second key)\nabout=Jumps, climbs and vaults.\ndefault=X\n",
            "id=holster\nname=Holster\nabout=Puts the weapon away with one press.\ndefault=\n",
            "id=menu_next_tab\nname=Menu next tab\n",
        ] {
            assert!(page.contains(want), "{want}");
        }
        assert!(!page.contains("mouse_speed") && !page.contains("about=\n"), "a key without a note");
        // Every key setting really takes a key, every other one doesn't have to.
        for (name, value) in settings(DEFAULT) {
            assert!(!is_key(&name) || written_key(&value).is_ok(), "{name}");
        }
    }

    /// `key` on every action in turn: the file always reads. One test a key, so they run side by side.
    fn any_action_takes(key: &str) {
        for (name, _) in settings(DEFAULT).iter().filter(|(n, _)| is_key(n)) {
            let (_, notes) = read(&format!("{name}={key}\n"));
            assert!(notes.is_empty(), "{name}={key}: {notes:?}");
        }
    }

    #[test]
    fn any_action_takes_a_plain_key() {
        any_action_takes("F12");
    }

    #[test]
    fn any_action_takes_a_mouse_button() {
        any_action_takes("Mouse4");
    }

    #[test]
    fn any_action_takes_both_shift_keys() {
        any_action_takes("Shift");
    }

    #[test]
    fn any_action_takes_no_key() {
        any_action_takes("none");
    }
}

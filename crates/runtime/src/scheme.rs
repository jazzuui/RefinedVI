//! RefinedVI: Settings > Control Scheme draws the pad with a word beside each button ("Accelerate"), once for on
//! foot, once for a car, and so on. It asks for its pictures by the buttons' numbers (`INPUT_37`: RT), and what a
//! button does differs from drawing to drawing and from scheme to scheme. So the picture follows the word: it is
//! the key of the action the word stands for, in the place the title over the pad names.
//!
//! The words are known by their numbers in the game's texts, so this works in every language: the game's own
//! lookup (0x1410FBF80, number in, text out) gives each word as the page has it, apart from capitals. The words
//! below are the English ones, for the case that the lookup isn't where it should be.

use alloc::string::String;
use alloc::vec::Vec;

use crate::config::{Config, Pad};
use crate::icons;
use truekeys_host::lock::Lock;
use truekeys_host::os::read_memory;

// A widget of the page: its parent, its id, its children (how many, the list), a text.
const PARENT: usize = 0x70;
const ID: usize = 0x134;
const KID_COUNT: usize = 0x16C;
const KIDS: usize = 0x170;
const TEXT: usize = 0x1B0;
/// The word beside a picture (both in one row), and the title over the pad (beside the columns of rows).
const WORD: u32 = 0x9075_B354;
const TITLE: u32 = 0xE518_13B4;

/// The game's texts by number, and the first bytes of that function.
const TEXT_BY_NUMBER: usize = 0x010F_BF80;
const TEXT_BY_NUMBER_HEAD: [u8; 14] = [0x48, 0x83, 0xEC, 0x28, 0x41, 0x89, 0xD0, 0x89, 0xCA, 0x48, 0x8D, 0x4C, 0x24, 0x20];

/// What a drawing is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Foot,
    Melee,
    Car,
    Air,
    Bicycle,
    Water,
    Chute,
}
use Place::*;

/// What a picture shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shows {
    /// The key of this action in this state.
    Key(&'static str, &'static str),
    /// The key of this action in this layer or section, else on foot.
    Layer(&'static str, &'static str),
    /// The keys of all these actions in this state: what a controller does with one stick.
    Stick(&'static str, &'static [&'static str]),
}
use Shows::*;

const STEER: Shows = Stick("car", &["VEH_MOVE_LEFT_ONLY", "VEH_MOVE_RIGHT_ONLY"]);
const GLIDE: Shows = Stick("foot", &["PARACHUTE_TURN_LEFT_ONLY", "PARACHUTE_TURN_RIGHT_ONLY"]);
const PITCH_ROLL: Shows = Stick("plane", &["VEH_FLY_PITCH_DOWN_ONLY", "VEH_FLY_PITCH_UP_ONLY", "VEH_FLY_ROLL_LEFT_ONLY", "VEH_FLY_ROLL_RIGHT_ONLY"]);
const TURN_LEAN: Shows = Stick("bicycle", &["VEH_MOVE_LEFT_ONLY", "VEH_MOVE_RIGHT_ONLY", "LS_UP", "LS_DOWN"]);

/// The game draws one picture for a stick, so the library has one with all its keys for each of these, from
/// this number on (several.rs).
pub const STICKS_BASE: u32 = 2100;
const STICKS: [Shows; 4] = [STEER, GLIDE, PITCH_ROLL, TURN_LEAN];

/// The titles: their numbers, the English words, the place.
const TITLES: &[(&[u32], &str, Place)] = &[
    (&[0x5D43_E54A], "On Foot", Foot),
    (&[0x30A7_19B0, 0x685D_C423], "Aiming", Foot),
    (&[0xB8F1_4CB5, 0xCE1B_B007], "Melee", Melee),
    (&[0xAB92_A525], "Land / Water Vehicles", Car),
    (&[0xBFC9_5CFE], "Aircraft", Air),
    (&[0xC3B7_3890], "Bicycle", Bicycle),
    (&[0x1DF6_8BDF], "Swimming", Water),
    (&[0xDF22_1095], "Parachute", Chute),
];

/// The words: their numbers, the English ones, where they mean this (none: everywhere else), what is shown.
const WORDS: &[(&[u32], &str, &[Place], Shows)] = &[
    (&[0x4390_584C, 0xCB00_9A0E], "Map", &[], Key("foot", "MAP")),
    (&[0x327B_3552], "Pause", &[], Key("menu", "FRONTEND_PAUSE")),
    (&[0xEA1F_F812], "Holster", &[], Key("foot", "OPEN_WHEEL_MENU")),
    (&[0x2315_81DC, 0x9A30_94A8], "Loadout", &[], Key("foot", "OPEN_WHEEL_MENU")),
    (&[0x1FB6_98CB], "Look Behind", &[], Key("foot", "LOOK_BEHIND")),
    (&[0xF0B6_444C], "Cellphone", &[], Key("foot", "PHONE")),
    (&[0x2DEA_28C4], "WAiNK App", &[], Key("foot", "PHONE")),
    (&[0xD0B1_34FC], "Radio Controls", &[], Key("foot", "ON_FOOT_NEXT_RADIO")),
    (&[0xA5E9_C5DE], "Radio Menu", &[], Key("foot", "ON_FOOT_NEXT_RADIO")),
    (&[0xA9FB_5FF7], "Objective / Minimap", &[], Key("foot", "SELECT_RADAR_MODE")),
    (&[0x183E_7DB8], "Objective", &[], Key("foot", "SELECT_RADAR_MODE")),
    (&[0x471F_92B8], "Quick Navigation", &[], Key("foot", "SELECT_RADAR_MODE")),
    (&[0x2447_2C83], "Partner Menu", &[], Key("foot", "SHOW_SWITCH_CHARACTER")),
    // On foot, aiming, swimming.
    (&[0xD2D9_D7F3], "Detonate Explosives", &[], Key("foot", "DETONATE")),
    (&[0x98F1_19EA, 0x9B1D_0643], "Crouch", &[], Key("foot", "DUCK")),
    (&[0x74BD_EF00], "Cover", &[], Key("foot", "COVER")),
    (&[0xB1FC_3FF2], "Shoot", &[Car, Bicycle], Key("car", "VEH_CAR_ATTACK")),
    (&[0xB1FC_3FF2], "Shoot", &[Air], Key("plane", "VEH_FLY_ATTACK")),
    (&[0xB1FC_3FF2], "Shoot", &[Chute], Key("foot", "PARACHUTE_ATTACK")),
    (&[0xB1FC_3FF2], "Shoot", &[], Key("foot", "ATTACK")),
    (&[0x8FA1_D780, 0xD826_55BA, 0xDCA4_4D5E], "Interact", &[], Key("foot", "ENTER")),
    (&[0x146F_413C], "Jump / Climb", &[], Key("foot", "JUMP")),
    (&[0xB8F1_4CB5, 0xCE1B_B007], "Melee", &[Car, Bicycle, Air], Key("car", "VEHICLE_MELEE")),
    (&[0xB8F1_4CB5, 0xCE1B_B007], "Melee", &[], Key("foot", "MELEE_ATTACK")),
    (&[0x1AFD_75D9, 0x2350_A94F], "Run", &[], Key("foot", "SPRINT")),
    (&[0x9567_1D5E], "Sprint", &[], Key("foot", "SPRINT")),
    (&[0x1278_19AB], "Aim / Interact", &[], Key("foot", "AIM")),
    (&[0xE807_CB9B], "Aim / Strafe", &[], Key("foot", "AIM")),
    (&[0x7D3A_C448], "Zoom Scope In", &[], Key("foot", "SNIPER_ZOOM_IN_SECONDARY")),
    (&[0xE71E_276C], "Zoom Scope Out", &[], Key("foot", "SNIPER_ZOOM_OUT_SECONDARY")),
    (&[0x5BEB_FDF9], "Switch Shoulder", &[], Key("foot", "SWITCH_SHOULDER")),
    (&[0xC0D4_B98C], "Quick Swap Weapon", &[], Key("foot", "QUICK_SWAP_WEAPON")),
    (&[0xF2D6_3575], "Zoom / Throw Path", &[], Key("foot", "ACCURATE_AIM")),
    (&[0xBDB7_5297], "Quick Throw", &[], Key("foot", "QUICK_THROW")),
    (&[0x00E1_187D], "Rest", &[], Key("foot", "DYNAMIC_REST_SCENARIO")),
    (&[0xF0BD_4512], "Dive", &[], Key("foot", "DIVE")),
    (&[0x02CA_CA68], "Surface", &[], Key("foot", "DIVE_ASCEND")),
    (&[0xB36E_F677], "Swim Faster", &[], Key("foot", "SPRINT")),
    // A fight: the left button strikes there ([melee]).
    (&[0x89F5_5AEB], "Lock-On / Strafe", &[], Key("foot", "AIM")),
    (&[0x7838_2728], "Grapple", &[], Key("foot", "MELEE_GRAPPLE")),
    (&[0xEEBF_FDAC], "Block / Dodge", &[], Key("foot", "MELEE_BLOCK")),
    (&[0x71D2_3A88], "Punch / Kick", &[], Layer("melee", "MELEE_ATTACK")),
    // Cars, boats, motorbikes.
    (&[0x9CC4_F218, 0xC73C_3352], "Brake / Reverse", &[], Key("car", "VEH_BRAKE")),
    (&[0x3F2A_BFA4], "Accelerate", &[], Key("car", "VEH_ACCELERATE")),
    (&[0x4CF1_4125], "Indicate Left", &[], Key("car", "VEH_INDICATOR_LEFT")),
    (&[0xB874_A0BF], "Indicate Right", &[], Key("car", "VEH_INDICATOR_RIGHT")),
    (&[0x6EF0_68B2], "Horn / Nitrous", &[], Key("car", "VEH_HORN")),
    (&[0xE1CF_434E], "Nitrous", &[], Key("car", "VEH_CAR_BOOST")),
    (&[0x8DFF_7C9E], "Headlights", &[], Key("car", "VEH_HEADLIGHT_NEXT")),
    (&[0x890C_DB85], "Handbrake", &[], Key("car", "VEH_HANDBRAKE")),
    (&[0xCC83_3D13], "Exit Vehicle", &[], Key("car", "VEH_EXIT")),
    (&[0x7B68_3684], "Duck", &[], Key("car", "VEH_DUCK")),
    (&[0x5EC3_B095, 0xE52C_1832], "Turn", &[Car, Bicycle, Air], STEER),
    (&[0x5EC3_B095, 0xE52C_1832], "Turn", &[Chute], GLIDE),
    // In the air.
    (&[0xA853_3145], "Throttle Up", &[], Key("plane", "VEH_FLY_THROTTLE_UP")),
    (&[0x12FF_9821], "Throttle Down", &[], Key("plane", "VEH_FLY_THROTTLE_DOWN")),
    (&[0x9D82_F526], "Yaw Left", &[], Key("plane", "VEH_FLY_YAW_LEFT")),
    (&[0x762E_2279], "Yaw Right", &[], Key("plane", "VEH_FLY_YAW_RIGHT")),
    // The gear is on the horn's button, for which an aircraft has a key of its own as well.
    (&[0x651D_CF3E], "Undercarriage", &[], Layer("plane", "VEH_HORN")),
    (&[0xB599_9298], "Pitch / Roll", &[], PITCH_ROLL),
    // Bicycles.
    (&[0x7C53_6095], "Pedal / Move Forward", &[], Key("bicycle", "VEH_PUSHBIKE_PEDAL")),
    (&[0x9515_0FAD], "Pedal / Sprint", &[], Key("bicycle", "VEH_PUSHBIKE_SPRINT_ALT")),
    (&[0xDD98_DE80], "Front Brake", &[], Key("bicycle", "VEH_PUSHBIKE_FRONT_BRAKE")),
    (&[0x20E7_110D], "Rear Brake / Reverse", &[], Key("bicycle", "VEH_PUSHBIKE_REAR_BRAKE")),
    (&[0x3B24_EA6C], "Bell", &[], Key("bicycle", "VEH_PUSHBIKE_BELL")),
    (&[0x2D3E_E7DB], "Bunnyhop", &[], Key("bicycle", "VEH_PUSHBIKE_JUMP")),
    (&[0xF07F_D0D7], "Dismount", &[], Key("bicycle", "VEH_EXIT")),
    (&[0x6BC3_D628], "Turn / Lean", &[], TURN_LEAN),
    // Under a parachute.
    (&[0x7AE1_BE30], "Brake Left", &[], Key("foot", "PARACHUTE_BRAKE_LEFT")),
    (&[0x03EF_0FB4], "Brake Right", &[], Key("foot", "PARACHUTE_BRAKE_RIGHT")),
    (&[0x73A0_F646], "Detach Parachute", &[], Key("foot", "PARACHUTE_DETACH")),
    (&[0x3E9A_1E2D], "Open Parachute", &[], Key("foot", "PARACHUTE_DEPLOY")),
];

/// The words in the language the game has now, in capitals: titles and words, each with its place in the table.
struct Spoken {
    titles: Vec<(String, usize)>,
    words: Vec<(String, usize)>,
}

fn spoken(lookup: impl Fn(u32) -> Option<String>) -> Spoken {
    let each = |numbers: &[u32], english: &str, i: usize, out: &mut Vec<(String, usize)>| {
        for &n in numbers {
            let said = lookup(n).filter(|t| !t.is_empty()).unwrap_or_else(|| String::from(english)).to_uppercase();
            if !out.iter().any(|(t, at)| *at == i && *t == said) {
                out.push((said, i));
            }
        }
    };
    let mut s = Spoken { titles: Vec::new(), words: Vec::new() };
    for (i, (numbers, english, _)) in TITLES.iter().enumerate() {
        each(numbers, english, i, &mut s.titles);
    }
    for (i, (numbers, english, _, _)) in WORDS.iter().enumerate() {
        each(numbers, english, i, &mut s.words);
    }
    s
}

impl Spoken {
    /// What the word under this title shows (None: not a word of the page).
    fn find(&self, title: &str, word: &str) -> Option<Shows> {
        let (title, word) = (title.trim().to_uppercase(), word.trim().to_uppercase());
        let place = self.titles.iter().find(|(t, _)| *t == title).map(|&(_, i)| TITLES[i].2);
        let hits = || self.words.iter().filter(|(t, _)| *t == word).map(|&(_, i)| &WORDS[i]);
        hits()
            .find(|w| place.is_some_and(|p| w.2.contains(&p)))
            .or_else(|| hits().find(|w| w.2.is_empty()))
            .map(|w| w.3)
    }
}

/// A key's picture, or one of the library's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Picture {
    Key(u16),
    Icon(u32),
}

/// The picture for `shows` with the player's keys. None when there is no key for it.
pub fn picture(cfg: &Config, shows: Shows) -> Option<Picture> {
    match shows {
        Key(state, action) => icons::key_for_action(cfg, state, action).map(Picture::Key),
        Layer(layer, action) => icons::key_with_layer(cfg, "foot", layer, action).map(Picture::Key),
        Stick(..) => match stick_keys(cfg, shows)[..] {
            [] => None,
            [one] => Some(Picture::Key(one)),
            _ => STICKS.iter().position(|&s| s == shows).map(|i| Picture::Icon(STICKS_BASE + i as u32)),
        },
    }
}

/// The keys of a stick, each once.
fn stick_keys(cfg: &Config, stick: Shows) -> Vec<u16> {
    let Stick(state, actions) = stick else { return Vec::new() };
    let mut keys = Vec::new();
    for &name in actions {
        let key = match name {
            "LS_UP" => icons::key_for(cfg, state, Pad::LeftStick(0.0, -1.0), name),
            "LS_DOWN" => icons::key_for(cfg, state, Pad::LeftStick(0.0, 1.0), name),
            _ => icons::key_for_action(cfg, state, name),
        };
        if let Some(key) = key.filter(|k| !keys.contains(k)) {
            keys.push(key);
        }
    }
    keys
}

/// The keys on each of the library's pictures from [`STICKS_BASE`] on.
pub fn sticks(cfg: &Config) -> Vec<Vec<u16>> {
    STICKS.iter().map(|&s| stick_keys(cfg, s)).collect()
}

/// A picture of the page: its widget and its token's place, the word last seen beside it, what it shows, when to
/// look again.
struct Seen {
    widget: usize,
    token: usize,
    words: u64,
    shows: Option<Shows>,
    next: u64,
}

struct Page {
    seen: Vec<Seen>,
    spoken: Option<Spoken>,
    /// When the words were last taken from the game (the language can be changed two pages on).
    taken: u64,
}

static PAGE: Lock<Page> = Lock::new(Page { seen: Vec::new(), spoken: None, taken: 0 });

fn u32_at(p: usize) -> Option<u32> {
    let mut b = [0; 4];
    read_memory(p, &mut b).then(|| u32::from_le_bytes(b))
}

fn ptr_at(p: usize) -> Option<usize> {
    let mut b = [0; 8];
    read_memory(p, &mut b).then(|| u64::from_le_bytes(b) as usize).filter(|&v| v >= 0x1_0000)
}

fn kid(w: usize, id: u32) -> Option<usize> {
    let count = u32_at(w + KID_COUNT).filter(|n| (1..=32).contains(n))? as usize;
    let list = ptr_at(w + KIDS)?;
    (0..count).filter_map(|i| ptr_at(list + 8 * i)).find(|&k| u32_at(k + ID) == Some(id))
}

/// A C string of at most 127 bytes there.
fn text_at(p: usize) -> Option<String> {
    let mut b = [0u8; 128];
    // A text can end right before memory that can't be read.
    let read = [128, 64, 32, 16, 8].into_iter().find(|&n| read_memory(p, &mut b[..n]))?;
    let end = b[..read].iter().position(|&c| c == 0)?;
    core::str::from_utf8(&b[..end]).ok().map(String::from)
}

/// The word beside the picture `w`, and the title of its drawing.
fn words_of(w: usize) -> Option<(String, String)> {
    let row = ptr_at(w + PARENT)?;
    let word = text_at(ptr_at(kid(row, WORD)? + TEXT)?)?;
    let panel = ptr_at(ptr_at(row + PARENT)? + PARENT)?;
    let title = text_at(ptr_at(kid(panel, TITLE)? + TEXT)?)?;
    Some((title, word))
}

/// The game's text with this number, in the language it has now.
fn game_text(base: usize, number: u32) -> Option<String> {
    let mut head = [0u8; TEXT_BY_NUMBER_HEAD.len()];
    if !read_memory(base + TEXT_BY_NUMBER, &mut head) || head != TEXT_BY_NUMBER_HEAD {
        return None;
    }
    // SAFETY: the supported build's lookup (the bytes above), as the game's own pages call it: a number, and
    // whether an unknown one gives an empty text (no: null). It takes its own lock and changes nothing.
    let at = unsafe {
        let lookup: unsafe extern "system" fn(u32, u8) -> usize = core::mem::transmute(base + TEXT_BY_NUMBER);
        lookup(number, 0)
    };
    if at < 0x1_0000 { None } else { text_at(at) }
}

/// Whether a token asks for a picture by its number (`~INPUT_37~`), as only this page does.
pub fn asks_by_number(token: &str) -> bool {
    token.trim_start_matches('~').strip_prefix("INPUT_").is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
}

/// Before a picture of the page is updated: reads the word beside it. True when the picture has to be made
/// again, because the word is another one now. `token`: where its token lies; `due`: it is about to be made anyway.
pub fn look(base: usize, w: usize, token: usize, due: bool, now: u64) -> bool {
    let Some(mut page) = PAGE.try_lock() else { return false };
    let page = &mut *page;
    let at = page.seen.iter().position(|s| s.widget == w);
    if at.is_some_and(|i| page.seen[i].is_known(token, due, now)) {
        return false;
    }
    let Some((title, word)) = words_of(w) else { return false };
    let words = title.bytes().chain([0]).chain(word.bytes()).fold(0xCBF2_9CE4_8422_2325u64, |h, c| (h ^ u64::from(c)).wrapping_mul(0x100_0000_01B3));
    let i = at.unwrap_or_else(|| {
        if page.seen.len() >= 64 {
            page.seen.clear();
        }
        page.seen.push(Seen { widget: w, token, words: 0, shows: None, next: 0 });
        page.seen.len() - 1
    });
    page.seen[i].next = now + 100;
    if page.seen[i].words == words && page.seen[i].token == token {
        return false;
    }
    let take = |page: &mut Page| {
        page.spoken = Some(spoken(|n| game_text(base, n)));
        page.taken = now;
    };
    if page.spoken.is_none() {
        take(page);
    }
    let find = |page: &Page| page.spoken.as_ref().and_then(|s| s.find(&title, &word));
    let mut shows = find(page);
    if shows.is_none() && now.saturating_sub(page.taken) > 2000 {
        take(page);
        shows = find(page);
    }
    if page.seen[i].shows != shows {
        truekeys_host::log::line(format_args!("keycaps: Control Scheme, {title}: {word} -> {shows:?}"));
    }
    page.seen[i].now_shows(token, words, shows)
}

impl Seen {
    /// Whether the word was read a moment ago and nothing has happened since. A row of the page that is picked
    /// again gets its pictures twice within three frames, with a token at another place the second time.
    fn is_known(&self, token: usize, due: bool, now: u64) -> bool {
        !due && self.token == token && now < self.next
    }

    /// Takes over what is there now. True when the picture has to be made again: it shows something else, or its
    /// token lies elsewhere, so that the picture made since couldn't be found here ([`of_token`]).
    fn now_shows(&mut self, token: usize, words: u64, shows: Option<Shows>) -> bool {
        let again = self.shows != shows || (self.token != token && shows.is_some());
        *self = Seen { token, words, shows, ..*self };
        again
    }
}

/// What the picture whose token lies here shows: of several, the one that was looked at last (a token's place can
/// have been that of another one, on a page that is gone).
pub fn of_token(token: usize) -> Option<Shows> {
    PAGE.try_lock()?.seen.iter().filter(|s| s.token == token).max_by_key(|s| s.next).and_then(|s| s.shows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Config {
        Config::parse(&truekeys_controls::keys_file::config_text(text).0).0
    }

    fn shown(cfg: &Config, title: &str, word: &str) -> String {
        match spoken(|_| None).find(title, word).and_then(|s| picture(cfg, s)) {
            Some(Picture::Key(k)) => crate::config::key_name(k),
            Some(Picture::Icon(n)) => sticks(cfg)[(n - STICKS_BASE) as usize].iter().map(|&k| crate::config::key_name(k)).collect::<Vec<_>>().join(" "),
            None => String::from("-"),
        }
    }

    #[test]
    fn every_action_of_the_words_is_one_of_the_games() {
        let names = include_str!("../../../data/actions.tsv");
        for (_, word, _, shows) in WORDS {
            let actions = match shows {
                Key(_, action) | Layer(_, action) => core::slice::from_ref(action),
                Stick(_, actions) => actions,
            };
            for action in actions.iter().filter(|a| !a.starts_with("LS_")) {
                let name = alloc::format!("\tINPUT_{action}");
                assert!(names.lines().any(|l| l.trim_end().ends_with(&name)), "{word}: {action}");
            }
        }
    }

    #[test]
    fn a_picture_follows_the_word_beside_it() {
        let cfg = keys("");
        for (title, word, key) in [
            ("ON FOOT", "MAP", "V"), ("ON FOOT", "PAUSE", "Esc"), ("ON FOOT", "HOLSTER", "Tab"), ("ON FOOT", "SHOOT", "Mouse1"),
            ("ON FOOT", "MELEE", "R"), ("ON FOOT", "RUN", "LShift"), ("ON FOOT", "DETONATE EXPLOSIVES", "G"), ("ON FOOT", "CROUCH", "LCtrl"),
            ("AIMING", "SWITCH SHOULDER", "X"), ("AIMING", "ZOOM / THROW PATH", "V"), ("AIMING", "ZOOM SCOPE IN", "WheelUp"),
            ("MELEE", "PUNCH / KICK", "Mouse1"), ("MELEE", "GRAPPLE", "R"), ("MELEE", "LOCK-ON / STRAFE", "Mouse2"),
            ("LAND / WATER VEHICLES", "ACCELERATE", "W"), ("LAND / WATER VEHICLES", "BRAKE / REVERSE", "S"),
            ("LAND / WATER VEHICLES", "HORN / NITROUS", "Mouse5"), ("LAND / WATER VEHICLES", "HEADLIGHTS", "H"),
            ("LAND / WATER VEHICLES", "HANDBRAKE", "Space"), ("LAND / WATER VEHICLES", "SHOOT", "Mouse1"),
            ("LAND / WATER VEHICLES", "INDICATE LEFT", "Left"), ("LAND / WATER VEHICLES", "INDICATE RIGHT", "Right"),
            ("LAND / WATER VEHICLES", "EXIT VEHICLE", "F"), ("LAND / WATER VEHICLES", "TURN", "A D"),
            ("AIRCRAFT", "THROTTLE UP", "W"), ("AIRCRAFT", "THROTTLE DOWN", "S"), ("AIRCRAFT", "YAW LEFT", "Q"), ("AIRCRAFT", "YAW RIGHT", "E"),
            ("AIRCRAFT", "UNDERCARRIAGE", "G"), ("AIRCRAFT", "PITCH / ROLL", "LShift LCtrl A D"), ("BICYCLE", "TURN / LEAN", "A D LShift LCtrl"),
            ("BICYCLE", "PEDAL / MOVE FORWARD", "W"), ("BICYCLE", "PEDAL / SPRINT", "LShift"), ("BICYCLE", "BUNNYHOP", "Space"),
            ("BICYCLE", "REAR BRAKE / REVERSE", "Q"), ("BICYCLE", "DISMOUNT", "F"),
            ("SWIMMING", "DIVE", "LCtrl"), ("SWIMMING", "SURFACE", "LShift"), ("SWIMMING", "SWIM FASTER", "LShift"),
            ("PARACHUTE", "DETACH PARACHUTE", "F"), ("PARACHUTE", "TURN", "A D"), ("SWIMMING", "TURN", "-"), ("PARACHUTE", "BRAKE LEFT", "Q"), ("PARACHUTE", "BRAKE RIGHT", "E"),
            ("PARACHUTE", "SHOOT", "Mouse1"), ("PARACHUTE", "OPEN PARACHUTE", "LShift"),
        ] {
            assert_eq!(shown(&cfg, title, word), key, "{title}: {word}");
        }
        // The player's own keys.
        let own = keys("accelerate=Up\nhorn=N\nshoot=Mouse4\n");
        assert_eq!(shown(&own, "LAND / WATER VEHICLES", "ACCELERATE"), "Up");
        assert_eq!(shown(&own, "LAND / WATER VEHICLES", "HORN / NITROUS"), "N");
        let own = keys("steer_left=Left\nsteer_right=Right\nroll_left=Num4\nroll_right=Num6\nlanding_gear=none\n");
        assert_eq!(shown(&own, "LAND / WATER VEHICLES", "TURN"), "Left Right");
        assert_eq!(shown(&own, "AIRCRAFT", "PITCH / ROLL"), "LShift LCtrl Num4 Num6");
        assert_eq!(shown(&own, "AIRCRAFT", "UNDERCARRIAGE"), "Mouse5");
        // A word the table hasn't.
        assert_eq!(shown(&cfg, "ON FOOT", "SOMETHING NEW"), "-");
    }

    #[test]
    fn the_words_are_those_of_the_games_language() {
        let german = spoken(|n| match n {
            0xAB92_A525 => Some(String::from("Land-/Wasserfahrzeuge")),
            0x3F2A_BFA4 => Some(String::from("Beschleunigen")),
            0xB1FC_3FF2 => Some(String::from("Schießen")),
            _ => None,
        });
        assert_eq!(german.find("LAND-/WASSERFAHRZEUGE", "BESCHLEUNIGEN"), Some(Key("car", "VEH_ACCELERATE")));
        assert_eq!(german.find("LAND-/WASSERFAHRZEUGE", "SCHIESSEN"), Some(Key("car", "VEH_CAR_ATTACK")));
        assert_eq!(german.find("ON FOOT", "SCHIESSEN"), Some(Key("foot", "ATTACK")));
        assert_eq!(german.find("ON FOOT", "SHOOT"), None);
    }

    #[test]
    fn a_picture_is_made_again_when_its_word_or_its_token_is_another() {
        let mut s = Seen { widget: 1, token: 10, words: 0, shows: None, next: 0 };
        let (map, cover) = (Some(Key("foot", "MAP")), Some(Key("foot", "COVER")));
        assert!(s.now_shows(10, 5, map));
        assert!(!s.now_shows(10, 6, map), "the same word in another drawing");
        assert!(s.now_shows(11, 6, map), "a new token: made without us");
        assert!(s.now_shows(11, 7, cover));
        assert!(s.now_shows(11, 8, None) && !s.now_shows(12, 8, None), "no word of ours: the general rule stays");
    }

    /// Picked again, a row gets its pictures twice within three frames: the second time the word must be read too.
    #[test]
    fn a_picture_made_again_at_once_is_looked_at_again() {
        let s = Seen { widget: 1, token: 10, words: 5, shows: None, next: 1100 };
        assert!(s.is_known(10, false, 1040), "nothing happened: not every frame");
        assert!(!s.is_known(11, false, 1040), "another token");
        assert!(!s.is_known(10, true, 1040), "about to be made again");
        assert!(!s.is_known(10, false, 1100));
    }

    #[test]
    fn only_this_page_asks_by_number() {
        for (token, by_number) in [("~INPUT_37~", true), ("~INPUT_35|PromptStyle=1~", true), ("~INPUT_FRONTEND_LB~", false), ("INPUTHC_0x11e33690", false), ("~INPUT_~", false)] {
            assert_eq!(asks_by_number(token), by_number, "{token}");
        }
    }
}

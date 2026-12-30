//! RefinedVI: keycaps that say what the player's own keyboard says.
//!
//! The keycaps (glyphs.bin) are an American keyboard's. Letters and digits have the same codes everywhere, but the
//! keys with a sign on them say something else in most countries: the American ~ is \u{d6} in Germany. Those are
//! drawn here at the start, on an empty keycap and with a font of Windows.

use alloc::vec::Vec;

use crate::several::{Cap, SIZE};

/// The keys that differ from country to country: the code, and what our keycap of it means.
const SIGNS: [(u16, char); 12] = [
    (0xBA, ';'),
    (0xBB, '='),
    (0xBC, ','),
    (0xBD, '-'),
    (0xBE, '.'),
    (0xBF, '/'),
    (0xC0, '`'),
    (0xDB, '['),
    (0xDC, '\\'),
    (0xDD, ']'),
    (0xDE, '\''),
    (0xE2, '<'),
];

/// How high our keycaps' capital letters are, and their colour.
const CAPITAL: usize = 24;
const INK: [u8; 3] = [18, 18, 22];
/// So far in the keycap is a whole square.
const EDGE: usize = 8;
/// A sign smaller than this both ways (an accent) is drawn larger.
const TINY: usize = 14;

/// A letter as keyboards show it: the capital one, where that is one letter. An i on a key with signs is the Turkish
/// one, whose capital has a dot too; the key I itself never comes here.
fn capital(letter: char) -> char {
    if letter == 'i' {
        return '\u{130}';
    }
    let mut up = letter.to_uppercase();
    match (up.next(), up.next()) {
        (Some(one), None) => one,
        _ => letter,
    }
}

/// The keys whose keycap isn't right on this player's keyboard, what they say and a keycap that says it. `empty`:
/// any keycap of one letter.
pub fn keycaps(empty: Cap, said_by: impl Fn(u16) -> Option<char>) -> Vec<(u16, char, Vec<u8>)> {
    SIGNS
        .iter()
        .filter_map(|&(code, ours)| {
            let says = capital(said_by(code)?);
            Some((code, says, keycap(empty, (says != ours).then_some(says)?)?))
        })
        .collect()
}

/// `letter` in the middle of a keycap.
fn keycap(empty: Cap, letter: char) -> Option<Vec<u8>> {
    use truekeys_host::letter::draw;
    let mut drawn = draw(letter, CAPITAL)?;
    if drawn.width.max(drawn.height) < TINY {
        drawn = draw(letter, 2 * CAPITAL)?;
    }
    let (w, h) = (drawn.width, drawn.height);
    if w.max(h) > SIZE - 2 * EDGE {
        return None;
    }
    // Its own letter goes: white all over, and solid within the edge (the letter's rim is a little see-through).
    let mut out = empty.to_vec();
    let within = EDGE..SIZE - EDGE;
    for (i, point) in out.chunks_exact_mut(4).enumerate() {
        point[..3].fill(255);
        if within.contains(&(i % SIZE)) && within.contains(&(i / SIZE)) {
            point[3] = 255;
        }
    }
    let (left, top) = ((SIZE - w) / 2, (SIZE - h) / 2);
    for (i, &solid) in drawn.solid.iter().enumerate() {
        let at = 4 * ((top + i / w) * SIZE + left + i % w);
        for c in 0..3 {
            let (ink, solid) = (u32::from(INK[c]), u32::from(solid));
            out[at + c] = ((ink * solid + 255 * (255 - solid)) / 255) as u8;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut core::ffi::c_void;
    }

    /// The game has these two; a test program doesn't.
    fn with_windows() {
        for name in [&b"user32.dll\0"[..], b"gdi32.dll\0"] {
            // SAFETY: LoadLibraryA's documented signature; the names end with a 0.
            assert!(!unsafe { LoadLibraryA(name.as_ptr()) }.is_null());
        }
    }

    /// An empty keycap: white, with a see-through edge of three points.
    fn empty() -> Vec<u8> {
        (0..SIZE * SIZE)
            .flat_map(|i| if (3..61).contains(&(i % SIZE)) && (3..61).contains(&(i / SIZE)) { [255; 4] } else { [0; 4] })
            .collect()
    }

    #[test]
    fn nothing_is_left_of_the_letter_before() {
        with_windows();
        let mut a = empty();
        for x in 20..44 {
            a[4 * (30 * SIZE + x)..][..4].copy_from_slice(&[0, 0, 0, 250]);
        }
        assert_eq!(keycap(&a, 'I'), keycap(&empty(), 'I'));
        assert!(keycap(&a, 'I').is_some());
    }

    #[test]
    fn only_the_keys_that_say_something_else_are_drawn() {
        with_windows();
        // The American keyboard: ours are right. A key nobody knows anything of stays too.
        assert!(keycaps(&empty(), |code| SIGNS.iter().find(|s| s.0 == code).map(|s| s.1)).is_empty());
        assert!(keycaps(&empty(), |_| None).is_empty());
        // The Swedish one.
        let swedish = |code| Some(match code {
            0xBA => '\u{a8}', 0xBB => '+', 0xBF => '\'', 0xC0 => '\u{f6}', 0xDB => '\u{b4}', 0xDC => '\u{a7}',
            0xDD => '\u{e5}', 0xDE => '\u{e4}', 0xBC => ',', 0xBD => '-', 0xBE => '.', 0xE2 => '<', _ => return None,
        });
        let made = keycaps(&empty(), swedish);
        let says: Vec<_> = made.iter().map(|m| (m.0, m.1)).collect();
        assert_eq!(says, [(0xBA, '\u{a8}'), (0xBB, '+'), (0xBF, '\''), (0xC0, '\u{d6}'), (0xDB, '\u{b4}'), (0xDC, '\u{a7}'), (0xDD, '\u{c5}'), (0xDE, '\u{c4}')]);
        for (_, says, cap) in &made {
            // As solid as the empty one, something dark in the middle, nothing at the edge.
            assert!(cap.chunks(4).zip(empty().chunks(4)).all(|(a, b)| a[3] == b[3]), "{says}");
            let dark: Vec<_> = (0..SIZE * SIZE).filter(|i| cap[4 * i + 3] == 255 && cap[4 * i] < 100).map(|i| (i % SIZE, i / SIZE)).collect();
            assert!(dark.len() > 20 && dark.iter().all(|&(x, y)| (8..56).contains(&x) && (8..56).contains(&y)), "{says}: {}", dark.len());
        }
        // What isn't one letter as a capital stays as it is.
        assert_eq!([capital('\u{df}'), capital('\u{451}'), capital('+')], ['\u{df}', '\u{401}', '+']);
        // The Turkish keyboard's second I, beside L, has a dot, or its picture would be that of the key I.
        let turkish = keycaps(&empty(), |code| (code == 0xDE).then_some('i'));
        assert_eq!(turkish.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [(0xDE, '\u{130}')]);
        assert_ne!(Some(&turkish[0].2), keycap(&empty(), 'I').as_ref());
    }

    /// Writes the pictures as they are drawn on this PC, to look at them.
    #[test]
    #[ignore]
    fn write_the_pictures() {
        extern crate std;
        with_windows();
        // The first keycap of glyphs.bin, as in the game: A.
        let real = &include_bytes!("../../../assets/keycaps/glyphs.bin")[24..24 + 4 * SIZE * SIZE];
        let made = keycaps(real, truekeys_host::letter::said_by);
        let all: Vec<u8> = made.iter().flat_map(|m| m.2.iter().copied()).collect();
        std::fs::write(std::env::var("OUT").unwrap(), all).unwrap();
        std::println!("{:?}", made.iter().map(|m| m.1).collect::<Vec<_>>());
    }
}

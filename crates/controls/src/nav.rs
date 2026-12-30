//! RefinedVI: the menus' own way to move, FRONTEND_NAV_UP, _DOWN, _LEFT and _RIGHT (the pause menu's first
//! page moves by them). They are the only actions the game gives two inputs, the D-pad's and the stick's.
//!
//! A [native] key goes on every input of its action, so with W, S, A and D there nothing was left for the
//! arrow keys, and they did nothing on that page. Here the
//! D-pad's input gets the arrow key and the stick's the action's own key: either one moves, as with a
//! controller and as in the port's keyboard mode.

/// FRONTEND_NAV_UP to FRONTEND_NAV_RIGHT.
const ACTIONS: core::ops::RangeInclusive<usize> = 0x19E..=0x1A1;

/// The arrow key for an input of `action` with these controller `sources`, when it is the D-pad's.
pub fn arrow(action: usize, sources: &[u32]) -> Option<u16> {
    if !ACTIONS.contains(&action) {
        return None;
    }
    match sources {
        [0x3000] => Some(0x26), // up
        [0x3001] => Some(0x27), // right
        [0x3002] => Some(0x28), // down
        [0x3003] => Some(0x25), // left
        _ => None,
    }
}

/// An input's third field when a key takes the place of a stick. Its low byte says which half of the axis
/// counts: 1 the negative one (up, left), 0 the positive one, 2 both. A key held down is always a positive
/// value, so on a negative half it never counted: W and A did nothing in the menus while S and
/// D worked.
pub fn for_a_key(third: u32) -> u32 {
    if third & 0xFF == 1 { third & !0xFF } else { third }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number_of(name: &str) -> usize {
        let table = include_str!("../../../data/actions.tsv");
        let line = table.lines().find(|l| l.ends_with(&std::format!("\tINPUT_{name}"))).unwrap();
        usize::from_str_radix(line.split('\t').next().unwrap().trim_start_matches("0x"), 16).unwrap()
    }

    #[test]
    fn the_d_pads_input_gets_the_arrow_key() {
        for (name, source, key) in [
            ("FRONTEND_NAV_UP", 0x3000, 0x26),
            ("FRONTEND_NAV_RIGHT", 0x3001, 0x27),
            ("FRONTEND_NAV_DOWN", 0x3002, 0x28),
            ("FRONTEND_NAV_LEFT", 0x3003, 0x25),
        ] {
            assert_eq!(arrow(number_of(name), &[source]), Some(key), "{name}");
        }
    }

    #[test]
    fn the_sticks_input_keeps_the_actions_own_key() {
        for (name, source) in [("FRONTEND_NAV_UP", 0x3011), ("FRONTEND_NAV_LEFT", 0x3010)] {
            assert_eq!(arrow(number_of(name), &[source]), None, "{name}");
        }
    }

    #[test]
    fn no_other_action_is_touched() {
        // One input each: the player's key goes on it, whatever it is.
        for name in ["FRONTEND_UP", "GAME_MENU_UP", "SHOP_MENU_LEFT", "PHONE", "FRONTEND_PHOTO_MODE", "FRONTEND_MAP_NAV_UP"] {
            assert_eq!(arrow(number_of(name), &[0x3000]), None, "{name}");
        }
        assert_eq!(arrow(number_of("FRONTEND_NAV_UP"), &[0x3000, 0x3002]), None);
        assert_eq!(arrow(number_of("FRONTEND_NAV_UP"), &[]), None);
    }

    #[test]
    fn a_key_counts_on_either_half_of_a_stick() {
        assert_eq!(for_a_key(0x0000_0001), 0, "up and left");
        assert_eq!(for_a_key(0x0000_0000), 0, "down and right");
        assert_eq!(for_a_key(0xAB00_0001), 0xAB00_0000, "the other bits stay");
        assert_eq!(for_a_key(0x0000_0002), 2, "a whole axis stays one");
    }
}

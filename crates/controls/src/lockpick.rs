//! RefinedVI: whether a lockpick minigame (slim jim, hotwire, snap gun) is being played. The game asks for its
//! stick actions then (hooks.rs minigame_seen). A menu that opens or changes its page asks for them too, for up
//! to three quarters of a second, and was taken for a minigame: the mouse was a stick and the tab keys did
//! nothing for as long. Behind a menu the world stands still, in a minigame it never does.

/// Frames one question of the game counts for.
const LASTS: u32 = 6;
/// A menu asks one frame before its pause is set: the questions of a minigame go on for this many frames.
const WAITS: u32 = 2;

#[derive(Default)]
pub struct Lockpick {
    /// The frame of the last question from behind a menu, which doesn't count (0: none yet).
    menus: u32,
    /// The frame of the first question that does.
    first: Option<u32>,
}

impl Lockpick {
    /// One step: `asked` the frame the game last asked in (0: never), `paused` the world stands still.
    pub fn open(&mut self, frame: u32, asked: u32, paused: bool) -> bool {
        if paused {
            self.menus = asked;
        }
        if asked == self.menus || frame.wrapping_sub(asked) > LASTS {
            self.first = None;
            return false;
        }
        asked.wrapping_sub(*self.first.get_or_insert(asked)) >= WAITS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_menu_that_opens_is_no_minigame() {
        let mut l = Lockpick::default();
        assert!(!l.open(100, 0, false), "the game never asked");
        // The pause menu: its first question comes a frame before its pause, the last one 45 frames later.
        assert!(!l.open(101, 101, false));
        assert!((102..147).all(|f| !l.open(f, f, true)));
        // Closed at once: the last question is a recent one, and a menu's. One more comes as it goes.
        assert!((147..150).all(|f| !l.open(f, 146, false)));
        assert!((150..170).all(|f| !l.open(f, 150, false)));
    }

    #[test]
    fn a_minigame_lasts_as_long_as_the_game_asks() {
        let mut l = Lockpick::default();
        assert!(!l.open(500, 500, false));
        assert!(!l.open(501, 501, false));
        assert!(l.open(502, 502, false));
        // Not asked for in every frame, then no more.
        assert!((503..=508).all(|f| l.open(f, 502, false)));
        assert!(!l.open(509, 502, false));
    }

    #[test]
    fn the_pause_menu_over_a_minigame() {
        let mut l = Lockpick::default();
        assert!((10..20).fold(false, |_, f| l.open(f, f, false)));
        assert!((20..90).all(|f| !l.open(f, f.min(60), true)));
        assert!(!l.open(90, 90, false));
        assert!(!l.open(91, 91, false));
        assert!(l.open(92, 92, false));
    }
}

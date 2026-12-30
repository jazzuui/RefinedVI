//! Overlay mode (`[options] overlay_key`): for another mod's window drawn over the game. The game
//! still counts as in play then, so the cursor stays pinned to the centre (confine.rs) and clicks
//! and keys act behind the overlay. While the mode is on the cursor is out and free in the window,
//! and the game reads every action as let go. The overlay's own keyboard and mouse reads aren't
//! touched: only what the game reads from its actions is.

use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);

#[inline]
pub fn on() -> bool {
    ON.load(Relaxed)
}

/// Own the complete toggle press, including a hold that crosses a settings reload.
#[derive(Default)]
pub struct Switch {
    pressed: Option<u16>,
    on: bool,
}

impl Switch {
    // On the closing edge the same button could otherwise reach both its
    // gameplay alias and the game's own native action on every held frame.
    pub fn active(&self) -> bool {
        self.on || self.pressed.is_some()
    }

    /// Losing focus is not a release. Wait for a sample of the original key.
    pub fn step(&mut self, key: Option<u16>, focused: bool, down: impl Fn(u16) -> bool) -> Option<bool> {
        let was = self.active();
        if key.is_none() {
            self.on = false;
        }
        if focused {
            if let Some(code) = self.pressed {
                if !down(code) {
                    self.pressed = None;
                }
            } else if let Some(code) = key.filter(|&code| down(code)) {
                self.on = !self.on;
                self.pressed = Some(code);
            }
        }
        let active = self.active();
        (active != was).then_some(active)
    }

    /// Only accept a buffered exit press after the opening press has been released.
    pub fn exit_key(&self, key: Option<u16>) -> Option<u16> {
        key.filter(|&code| self.on && self.pressed.is_none() && code < crate::config::WHEEL_UP)
    }

}

/// Makes the state what the hooks see: the mode is on, or the game is [`Behind`] a mod's window.
pub fn publish(on: bool) {
    ON.store(on, Relaxed);
}

/// Whether the window in front is another mod's page (RefinedVI): one of the game's process that is not
/// the game's own window `game` and doesn't look like it (`other`: a helper window, or a dialog smaller than
/// the game's). Before the world is loaded such a window may press the game's keys itself (Start Menu's
/// Enter), so it isn't then.
pub fn page_in_front(world: bool, front: isize, game: isize, other: impl FnOnce() -> bool) -> bool {
    world && front != 0 && game != 0 && front != game && other()
}

/// RefinedVI: another mod's page in a window of its own is in front of the game's (ModMee's editor). The
/// keys and the mouse are that window's then, as the port has it too, and nothing has to be pressed for it.
/// The press that closes the page isn't the game's either: the keys count again once all are up.
#[derive(Default)]
pub struct Behind {
    on: bool,
    /// When the page went.
    gone_at: Option<u64>,
}

/// ... or this long after the page went: a key can stay down in the game's table when it was let go
/// over another window.
const LAST_PRESS_MS: u64 = 1000;

impl Behind {
    pub fn on(&self) -> bool {
        self.on
    }

    /// `page`: [`page_in_front`]. `any_down`: a key or a mouse button is down. Returns a change.
    pub fn step(&mut self, now: u64, page: bool, any_down: impl FnOnce() -> bool) -> Option<bool> {
        let was = self.on;
        if page {
            self.on = true;
            self.gone_at = None;
        } else if self.on {
            let gone = *self.gone_at.get_or_insert(now);
            if !any_down() || now.saturating_sub(gone) >= LAST_PRESS_MS {
                self.on = false;
                self.gone_at = None;
            }
        }
        (self.on != was).then_some(self.on)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::key_code;

    #[test]
    fn one_change_per_press() {
        for name in ["Mouse1", "Mouse5", "F6", "PageDown"] {
            let mut s = Switch::default();
            let key = key_code(name);
            for _ in 0..3 {
                assert_eq!(s.step(key, true, |_| false), None);
                assert_eq!(s.step(key, true, |_| true), Some(true));
                assert_eq!(s.step(key, true, |_| true), None);
                assert_eq!(s.step(key, true, |_| false), None);
                for _ in 0..10 {
                    assert_eq!(s.step(key, true, |_| true), None);
                    assert!(s.active());
                }
                assert_eq!(s.step(key, true, |_| false), Some(false));
                assert!(!s.active());
            }
        }
    }

    #[test]
    fn the_exit_listener_never_reuses_the_open_or_close_press() {
        let key = key_code("Mouse1");
        let mut s = Switch::default();
        for _ in 0..8 {
            assert_eq!(s.exit_key(key), None);
            assert_eq!(s.step(key, true, |_| true), Some(true));
            assert_eq!(s.exit_key(key), None);
            assert_eq!(s.step(key, true, |_| false), None);
            assert_eq!(s.exit_key(key), key);
            assert_eq!(s.step(key, true, |_| true), None);
            assert_eq!(s.exit_key(key), None);
            assert_eq!(s.step(key, true, |_| false), Some(false));
        }
    }

    #[test]
    fn a_mods_page_takes_the_keys_without_a_key_press() {
        let mut b = Behind::default();
        assert_eq!(b.step(0, false, || panic!("nothing to wait for")), None);
        // F5 opens the editor, and is still down.
        assert_eq!(b.step(16, true, || true), Some(true));
        assert_eq!(b.step(5000, true, || false), None);
        assert!(b.on());
        // Its window goes at the key's press: the game sees neither that press nor the hold.
        assert_eq!(b.step(6000, false, || true), None);
        assert_eq!(b.step(6200, false, || true), None);
        assert_eq!(b.step(6216, false, || false), Some(false));
        assert_eq!(b.step(6232, false, || panic!("over")), None);
        // Another one comes up while the first one's last key is down.
        b.step(7000, true, || false);
        assert_eq!(b.step(7016, false, || true), None);
        assert_eq!(b.step(7032, true, || true), None);
        assert_eq!(b.step(9000, false, || true), None, "the time starts again");
        // A key that never comes up again doesn't keep the game without keys.
        assert_eq!(b.step(9000 + LAST_PRESS_MS - 1, false, || true), None);
        assert_eq!(b.step(9000 + LAST_PRESS_MS, false, || true), Some(false));
        assert!(!b.on());
    }

    #[test]
    fn only_another_mods_window_is_a_page() {
        let (game, other) = (0x10, 0x20);
        assert!(page_in_front(true, other, game, || true));
        assert!(!page_in_front(true, other, game, || false), "a window like the game's: made anew by the port");
        assert!(!page_in_front(true, game, game, || panic!("the game's own")));
        assert!(!page_in_front(true, 0, game, || panic!("another program's")));
        assert!(!page_in_front(true, other, 0, || panic!("the game's isn't known yet")));
        assert!(!page_in_front(false, other, game, || panic!("Start Menu presses Enter for the game")));
    }

    #[test]
    fn taking_the_key_away_turns_it_off() {
        let mut s = Switch::default();
        s.step(key_code("F6"), true, |_| true);
        assert_eq!(s.step(None, true, |_| false), Some(false));
        assert_eq!(s.step(None, true, |_| panic!("no key to poll")), None);
    }

    #[test]
    fn closing_press_survives_focus_loss_and_live_remapping() {
        let click = key_code("Mouse1").unwrap();
        for next in [None, key_code("F6"), Some(click)] {
            let mut s = Switch::default();
            for down in [true, false, true] {
                s.step(Some(click), true, |_| down);
            }
            assert_eq!(s.step(next, false, |_| panic!("unfocused")), None);
            assert_eq!(s.step(next, true, |code| code == click), None);
            assert!(s.active());
            assert_eq!(s.step(next, true, |_| false), Some(false));
            if next != Some(click) {
                assert_eq!(s.step(next, true, |code| code == click), None);
                assert!(!s.active());
            }
        }
    }
}

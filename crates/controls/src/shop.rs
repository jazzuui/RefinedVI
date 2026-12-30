//! RefinedVI: the two mouse buttons on a shop's page (a rack of clothes, the gun shop's list). In the pause menu
//! a click takes the marked item when the pointer has not moved yet. In a shop that costs money: there the left
//! button only takes what is under the pointer when it goes down, or what the wheel has just picked.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

/// So long a click waits for what is under the pointer.
const WAIT_MS: u64 = 800;
/// The answer can come when the button is up again already: the click counts at least this long.
const CLICK_MS: u64 = 80;

/// A press so soon after a click that took something is the second half of a double click. It does nothing: at a rack
/// it would take the piece off again.
const DOUBLE_MS: u64 = 200;
/// A click is looked at this long after the last one that took something, at the earliest. By then the page which that
/// one opens is there, and the click is for the page before (menu.rs `SEEN_MS`).
pub const APART: Wait = Wait { ms: 300, frames: 18 };
/// The pointer marks nothing else until this long after a click: the game acts when the button is let go.
pub const AFTER: Wait = Wait { ms: 120, frames: 8 };

/// What the game does takes it a number of frames, so a slow PC gets more time: both have to go by.
pub struct Wait {
    ms: u64,
    frames: u32,
}

/// A moment, by the clock and by the game's UI frames.
pub struct Moment {
    ms: AtomicU64,
    frame: AtomicU32,
}

impl Moment {
    pub const fn new() -> Self {
        Self { ms: AtomicU64::new(0), frame: AtomicU32::new(0) }
    }

    pub fn set(&self, now: u64, frame: u32) {
        self.ms.store(now, Relaxed);
        self.frame.store(frame, Relaxed);
    }

    /// Whether it is that long ago.
    pub fn over(&self, wait: &Wait, now: u64, frame: u32) -> bool {
        now >= self.ms.load(Relaxed) + wait.ms && frame.wrapping_sub(self.frame.load(Relaxed)) >= wait.frames
    }

    /// Whether a press at that time (ms) and the click that took something here are a double click.
    pub fn double(&self, pressed: u64) -> bool {
        pressed < self.ms.load(Relaxed) + DOUBLE_MS
    }
}

/// Whose a button is while it is down.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Press {
    #[default]
    Up,
    /// The world's: it went down before the page opened. It does nothing on the page.
    World,
    /// The left one went down on the page then (ms), and what is under the pointer is being looked up.
    Asked(u64),
    /// The page's until it is let go, also when the page closes meanwhile; at least until then (ms). `up`: it has
    /// been let go before that.
    Page { until: u64, up: bool },
    /// Nobody's until it is let go: there was nothing under the pointer.
    Nobody,
}

impl Press {
    /// One step. `page`: a shop's page is open. `found`: whether the click is on an item (None: no answer yet).
    pub fn step(self, down: bool, page: bool, left: bool, found: Option<bool>, now: u64) -> Press {
        let new = || match (page, left) {
            (false, _) => Press::World,
            (true, true) => Press::Asked(now),
            (true, false) => Press::Page { until: now, up: false },
        };
        match self {
            Press::Asked(since) => match found {
                Some(true) if page => Press::Page { until: now + CLICK_MS, up: !down },
                None if page && now.saturating_sub(since) < WAIT_MS => self,
                _ if down => Press::Nobody,
                _ => Press::Up,
            },
            Press::Page { up: true, .. } if down => new(),
            Press::Page { until, .. } if !down && page && now < until => Press::Page { until, up: true },
            _ if !down => Press::Up,
            Press::Up => new(),
            was => was,
        }
    }

    /// Whether the game has the button down now.
    pub fn counts(self, page: bool) -> bool {
        match self {
            Press::World => !page,
            Press::Page { .. } => page,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The left button: (down, page, answer) for each step of 16 ms. Gives whether the game had it down.
    fn left(steps: &[(bool, bool, Option<bool>)]) -> alloc::vec::Vec<bool> {
        let mut press = Press::Up;
        steps.iter().enumerate().map(|(i, &(down, page, found))| {
            press = press.step(down, page, true, found, 1000 + 16 * i as u64);
            press.counts(page)
        }).collect()
    }

    #[test]
    fn a_click_takes_what_is_under_the_pointer() {
        let got = left(&[(false, true, None), (true, true, None), (true, true, None), (true, true, Some(true)), (true, true, None), (true, true, None)]);
        assert_eq!(got, [false, false, false, true, true, true], "held on, it stays down");
        // Let go before the answer came: the game still gets a click of 80 ms, one only.
        let mut quick = alloc::vec![(true, true, None), (false, true, None), (false, true, Some(true))];
        quick.extend([(false, true, None); 8]);
        assert_eq!(left(&quick), [false, false, true, true, true, true, true, false, false, false, false]);
    }

    #[test]
    fn a_click_on_nothing_does_nothing_until_it_is_let_go() {
        // Also when the pointer is dragged over an item afterwards.
        let got = left(&[(true, true, None), (true, true, Some(false)), (true, true, Some(true)), (true, true, None), (false, true, None), (true, true, None), (true, true, Some(true))]);
        assert_eq!(got, [false, false, false, false, false, false, true], "but the next one counts again");
        // A page that never answers.
        let mut mute = alloc::vec![(true, true, None); 52];
        mute.push((true, true, Some(true)));
        assert!(left(&mute).iter().all(|&down| !down));
    }

    #[test]
    fn the_next_click_can_come_soon() {
        // While the one before it still counts: the game sees that one end, then the next.
        let got = left(&[(true, true, None), (true, true, Some(true)), (false, true, None), (true, true, None), (true, true, Some(true)), (true, true, None)]);
        assert_eq!(got, [false, true, true, false, true, true]);
        // One on nothing does not take up the rest of it.
        let got = left(&[(true, true, None), (true, true, Some(true)), (false, true, None), (true, true, None), (true, true, Some(false)), (true, true, None)]);
        assert_eq!(got, [false, true, true, false, false, false]);
    }

    #[test]
    fn a_button_belongs_to_where_it_went_down() {
        // On the page: when the click closes it, nothing is hit behind it.
        let got = left(&[(true, true, None), (true, true, Some(true)), (true, false, None), (true, false, None), (false, false, None), (true, false, None)]);
        assert_eq!(got, [false, true, false, false, false, true]);
        // In the world: nothing on the page that opens, and the same again when that has closed.
        assert_eq!(left(&[(true, false, None), (true, true, None), (true, true, Some(true)), (true, false, None)]), [true, false, false, true]);
        // The page closes before the answer.
        assert_eq!(left(&[(true, true, None), (true, false, Some(true)), (true, false, None)]), [false; 3]);
    }

    #[test]
    fn a_slow_pc_gets_more_time() {
        // From the click that took something, at so many frames a second: when the next one is looked at.
        for (fps, wanted) in [(120, 300), (60, 300), (30, 600), (20, 900)] {
            let taken = Moment::new();
            taken.set(5000, 700);
            let first = (0..1000).step_by(10).find(|&ms| taken.over(&APART, 5000 + ms, 700 + (ms * fps / 1000) as u32));
            assert_eq!(first, Some(wanted), "{fps}");
        }
    }

    #[test]
    fn a_double_click_is_one_click() {
        // Taken 40 ms after the press; so long after that press the next one comes.
        let taken = Moment::new();
        taken.set(5040, 700);
        assert_eq!([100, 180, 230, 260, 330].map(|ms| taken.double(5000 + ms)), [true, true, true, false, false]);
    }

    #[test]
    fn the_right_button_waits_for_nothing() {
        let press = Press::Up.step(true, true, false, None, 1000);
        assert!(press.counts(true));
        assert_eq!(press.step(false, true, false, None, 1016), Press::Up);
        assert!(!press.step(true, false, false, None, 1016).counts(false), "it closed the page: no aiming");
    }
}

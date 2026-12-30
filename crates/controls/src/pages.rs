//! RefinedVI: which of the menu pages that are up is the one in front.
//!
//! A page that another one opens (Progress > Stats) has a UI system of its own. The page it was opened from
//! stays behind it as it was, shown and with its focus, though nothing of it can be seen: the pointer went on
//! moving the selection there, and Stats showed the figures of another row.
//! Neither page has a mark that says so, but the one that came last is in front.

/// One UI system.
#[derive(Clone, Copy, Default)]
pub struct Page {
    /// Since when it has screens (ms). 0: none.
    pub since: u64,
    /// One of its screens is shown and has the focus.
    pub live: bool,
    /// Width times height of what it is drawn in.
    pub area: f32,
}

/// Whether another page as big as the one at `i` came after it.
pub fn behind(pages: &[Page], i: usize) -> bool {
    let me = pages[i];
    pages.iter().enumerate().any(|(j, p)| j != i && p.live && p.since > me.since && p.area >= 0.95 * me.area)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: f32 = 3840.0 * 2160.0;
    const NONE: Page = Page { since: 0, live: false, area: 0.0 };

    #[test]
    fn the_page_that_came_last_is_in_front() {
        let progress = Page { since: 1000, live: true, area: SCREEN };
        let stats = Page { since: 9000, live: true, area: SCREEN };
        let up = [NONE, stats, progress, NONE];
        assert!(!behind(&up, 1), "Stats");
        assert!(behind(&up, 2), "Progress, behind it");
        assert!(!behind(&[NONE, NONE, progress, NONE], 2), "Progress again, once Stats is closed");
    }

    #[test]
    fn a_page_that_is_hidden_or_smaller_covers_nothing() {
        let settings = Page { since: 1000, live: true, area: SCREEN };
        assert!(!behind(&[settings, Page { since: 5000, live: false, area: SCREEN }], 0), "hidden");
        assert!(!behind(&[settings, Page { since: 5000, live: true, area: SCREEN / 4.0 }], 0), "a small one");
    }

    #[test]
    fn pages_first_seen_together_both_count() {
        let a = Page { since: 1000, live: true, area: SCREEN };
        assert!(!behind(&[a, a], 0) && !behind(&[a, a], 1));
    }
}

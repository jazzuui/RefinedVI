//! RefinedVI: which tab a click on a menu's tab bar is on, and how far that is from the current one
//! (menu.rs finds the widgets, the step sends the presses).
//!
//! What a tab bar is, and how its current tab shows, is from meonline42's work on VODKA (its pull
//! request 3860, GPL-3.0-or-later): a row of widgets of one kind; the widget above them holds the
//! current one's id (+0x1D0, the tabs have theirs at +0x134: Settings), or else the current one alone
//! shows its underline (the map).

use alloc::vec::Vec;

/// Whether the point is on one of these places (x, y, width, height), and they are a row: two or more, all
/// at the same height.
pub fn row_at(places: &[[f32; 4]], px: f32, py: f32) -> bool {
    places.len() > 1 && places.iter().all(|p| (p[1] - places[0][1]).abs() < 1.0) && places.iter().any(|p| on(p, px, py))
}

fn on(p: &[f32; 4], px: f32, py: f32) -> bool {
    px >= p[0] && px <= p[0] + p[2] && py >= p[1] && py <= p[1] + p[3]
}

/// One widget of a row, as far as a tab bar goes.
#[derive(Clone, Copy)]
pub struct Tab {
    /// x, y, width, height.
    pub at: [f32; 4],
    pub id: u32,
    /// How many visible widgets it is made of.
    pub parts: usize,
}

/// How many tabs from the current one of a row to the one at the point (negative: to the left). None: no
/// tab there, or no tab bar (none of them is the current one).
pub fn steps_to(mut tabs: Vec<Tab>, current_id: u32, px: f32, py: f32) -> Option<i32> {
    tabs.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let there = tabs.iter().position(|t| on(&t.at, px, py))? as i32;
    let by_id = tabs.iter().position(|t| t.id != 0 && t.id == current_id);
    // One tab is made of another number of parts than the others, which are all alike.
    let odd = || {
        let is_odd = |i: usize| {
            let mut others = tabs.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, t)| t.parts);
            let one = others.next();
            one != Some(tabs[i].parts) && others.all(|p| Some(p) == one)
        };
        (tabs.len() > 2).then(|| (0..tabs.len()).find(|&i| is_odd(i))).flatten()
    };
    Some(there - by_id.or_else(odd)? as i32)
}

/// A list at the left edge of the map (its icons) is at most this wide, and has this much around it (shares of
/// the screen).
pub const EDGE_LIST: f32 = 0.1;
const EDGE_AROUND: f32 = 0.012;

/// The point (0..1 each way) on `screen`, if the list at `list` is one at its left edge and has it.
pub fn on_edge_list(list: [f32; 4], screen: [f32; 4], nx: f32, ny: f32) -> Option<(f32, f32)> {
    let [sx, sy, sw, sh] = screen;
    let [x, y, w, h] = [(list[0] - sx) / sw, (list[1] - sy) / sh, list[2] / sw, list[3] / sh];
    let edge = x >= 0.0 && x + w <= EDGE_LIST && h > w;
    let has = nx <= x + w + EDGE_AROUND && ny >= y - EDGE_AROUND && ny <= y + h + EDGE_AROUND;
    (edge && has).then_some((sx + nx * sw, sy + ny * sh))
}

/// How many rows down from the picked one the point is (negative: up); a hidden row (None) is no step. None:
/// between two rows, or none is picked.
pub fn rows_to(rows: &[Option<[f32; 4]>], picked: Option<usize>, px: f32, py: f32) -> Option<i32> {
    let there = rows.iter().position(|r| r.is_some_and(|r| py >= r[1] && py <= r[1] + r[3] && px <= r[0] + r[2] + 1.0))?;
    let above = |to: usize| rows.iter().take(to).flatten().count() as i32;
    Some(above(there) - above(picked?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map's icons as they are at 3840 x 2160.
    #[test]
    fn a_click_on_the_maps_icons_counts_the_rows() {
        let screen = [0.0, 0.0, 3840.0, 2160.0];
        let list = [38.0, 236.0, 148.0, 992.0];
        let rows: Vec<_> = (0..9).map(|i| Some([38.0, 236.0 + 112.0 * i as f32, 148.0, 96.0])).collect();
        let click = |x: f32, y: f32| on_edge_list(list, screen, x / 1920.0, y / 1080.0);
        let (px, py) = click(53.0, 366.0).unwrap();
        assert_eq!(rows_to(&rows, Some(1), px, py), Some(3), "from the book to the magnifier");
        assert_eq!(rows_to(&rows, Some(4), px, py), Some(0), "it is picked already");
        let (px, py) = click(53.0, 142.0).unwrap();
        assert_eq!(rows_to(&rows, Some(8), px, py), Some(-8));
        // Between two rows, or while no row is picked: still no click on the map.
        let (px, py) = click(53.0, 170.0).unwrap();
        assert_eq!(rows_to(&rows, Some(1), px, py), None);
        assert_eq!(rows_to(&rows, None, px, 300.0), None);
        // The game leaves out a row it hides.
        let mut some = rows.clone();
        some[2] = None;
        let (px, py) = click(53.0, 366.0).unwrap();
        assert_eq!([rows_to(&some, Some(1), px, py), rows_to(&some, Some(5), px, py)], [Some(2), Some(-1)]);
        // On the map itself, and lists that are not at the edge.
        assert_eq!(click(130.0, 366.0), None);
        assert_eq!(click(53.0, 640.0), None);
        assert_eq!(click(53.0, 100.0), None);
        assert_eq!(on_edge_list([1200.0, 236.0, 148.0, 992.0], screen, 0.33, 0.3), None);
        assert_eq!(on_edge_list([0.0, 0.0, 3840.0, 2160.0], screen, 0.01, 0.3), None);
    }

    fn row(ids: [u32; 4], parts: [usize; 4]) -> Vec<Tab> {
        (0..4).map(|i| Tab { at: [100.0 * i as f32, 20.0, 90.0, 30.0], id: ids[i], parts: parts[i] }).collect()
    }

    #[test]
    fn a_click_goes_from_the_current_tab_to_the_one_under_it() {
        // Settings: the widget above holds the current tab's id.
        let settings = || row([11, 12, 13, 14], [3, 3, 3, 3]);
        assert_eq!(steps_to(settings(), 12, 350.0, 30.0), Some(2));
        assert_eq!(steps_to(settings(), 14, 10.0, 30.0), Some(-3));
        assert_eq!(steps_to(settings(), 13, 210.0, 30.0), Some(0));
        // The map: the current tab alone shows its underline.
        let map = || row([0; 4], [2, 3, 2, 2]);
        assert_eq!(steps_to(map(), 0, 310.0, 30.0), Some(2));
        assert_eq!(steps_to(map(), 0, 10.0, 30.0), Some(-1));
        // In the order they stand in, whatever the order they come in.
        let mut mixed = map();
        mixed.reverse();
        assert_eq!(steps_to(mixed, 0, 310.0, 30.0), Some(2));
    }

    #[test]
    fn what_is_no_tab_bar_is_left_alone() {
        let map = || row([0; 4], [2, 3, 2, 2]);
        assert_eq!(steps_to(map(), 0, 95.0, 30.0), None, "between two tabs");
        assert_eq!(steps_to(map(), 0, 10.0, 80.0), None, "below them");
        assert_eq!(steps_to(row([1, 2, 3, 4], [2; 4]), 9, 10.0, 30.0), None, "no current one");
        assert_eq!(steps_to(row([0; 4], [2, 3, 3, 2]), 0, 10.0, 30.0), None, "two that differ");
        assert_eq!(steps_to(Vec::new(), 0, 10.0, 30.0), None);
        assert_eq!(steps_to(map()[..2].to_vec(), 0, 10.0, 30.0), None, "of two, nobody knows which is odd");
        assert_eq!(steps_to(row([11, 12, 0, 0], [1; 4])[..2].to_vec(), 11, 110.0, 30.0), Some(1), "but an id tells");
    }

    #[test]
    fn a_row_stands_at_one_height() {
        let row = [[0.0, 20.0, 90.0, 30.0], [100.0, 20.4, 90.0, 30.0], [200.0, 20.0, 90.0, 30.0]];
        assert!(row_at(&row, 150.0, 40.0));
        assert!(!row_at(&row, 95.0, 40.0), "between two of them");
        assert!(!row_at(&row, 150.0, 60.0), "below them");
        assert!(!row_at(&row[..1], 50.0, 40.0), "one is no row");
        assert!(!row_at(&[], 50.0, 40.0));
        assert!(!row_at(&[row[0], [100.0, 60.0, 90.0, 30.0]], 50.0, 40.0), "one is lower");
    }
}

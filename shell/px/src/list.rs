// The geometry and the keyboard of a list that scrolls: rows of a fixed height, one selected, the scroll offset following the selection.
// The settings search and the clipboard history use these functions; the drawing of a row stays with the caller (a row is different
// everywhere, the rules of moving through them are not). Pure functions, tested here.

/// where the rows are: `first` is the space above row 0 (a counter, a heading), `row` the step between rows, `row_h` the height of a row
#[derive(Clone, Copy, Debug)]
pub struct Geom {
    pub row: i32,
    pub row_h: i32,
    pub first: i32,
}

impl Geom {
    pub fn top(&self, i: usize) -> i32 {
        self.first + i as i32 * self.row
    }

    pub fn content_height(&self, n: usize) -> i32 {
        self.first + n as i32 * self.row
    }

    /// the largest useful scroll offset for `n` rows in a window `view` high
    pub fn max_scroll(&self, n: usize, view: i32) -> i32 {
        (self.content_height(n) - view).max(0)
    }

    /// the new offset that shows row `i` whole: the first row also brings the counter above it into view; a row above the window is put
    /// near its top, a row below it near the bottom
    pub fn scroll_to_show(&self, i: usize, off: i32, view: i32) -> i32 {
        let top = self.top(i);
        let bottom = top + self.row_h;
        if i == 0 || top < off {
            if i == 0 {
                0
            } else {
                top - 6
            }
        } else if bottom + 8 > off + view {
            bottom + 8 - view
        } else {
            off
        }
    }
}

/// which row is selected: it belongs to the query it was chosen for; a new query starts at the first row
pub fn selected(chosen_for: &str, chosen: usize, query: &str, n: usize) -> usize {
    if chosen_for == query {
        chosen.min(n.saturating_sub(1))
    } else {
        0
    }
}

/// the row after moving down (`down`) or up from `cur` among `n` rows; the ends stop, they do not wrap (a long list is not a ring)
pub fn step(cur: usize, n: usize, down: bool) -> usize {
    if n == 0 {
        0
    } else if down {
        (cur + 1).min(n - 1)
    } else {
        cur.saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: Geom = Geom { row: 54, row_h: 48, first: 28 };

    #[test]
    fn rows_have_their_places() {
        assert_eq!(G.top(0), 28);
        assert_eq!(G.top(3), 28 + 3 * 54);
        assert_eq!(G.content_height(10), 28 + 540);
        assert_eq!(G.max_scroll(10, 300), 28 + 540 - 300);
        assert_eq!(G.max_scroll(2, 600), 0, "a short list does not scroll");
    }

    #[test]
    fn the_window_follows_the_selection_down_and_up() {
        let view = 300;
        let mut off = 0;
        for i in 0..20 {
            off = G.scroll_to_show(i, off, view);
            let (top, bottom) = (G.top(i) - off, G.top(i) + G.row_h - off);
            assert!(top >= 0 && bottom <= view, "row {i} is fully shown (top {top}, bottom {bottom})");
        }
        // back up: the row comes into view near the top, and row 0 brings the counter back
        for i in (0..20).rev() {
            off = G.scroll_to_show(i, off, view);
            let (top, bottom) = (G.top(i) - off, G.top(i) + G.row_h - off);
            assert!(top >= 0 && bottom <= view, "row {i} is fully shown going up");
        }
        assert_eq!(off, 0);
    }

    #[test]
    fn a_visible_row_does_not_move_the_window() {
        assert_eq!(G.scroll_to_show(2, 40, 400), 40);
    }

    #[test]
    fn the_selection_belongs_to_its_query() {
        assert_eq!(selected("dark", 4, "dark", 10), 4);
        assert_eq!(selected("dark", 4, "darker", 10), 0);
        assert_eq!(selected("dark", 9, "dark", 3), 2, "fewer rows now: the last one");
        assert_eq!(selected("x", 0, "x", 0), 0);
    }

    #[test]
    fn stepping_stops_at_the_ends() {
        assert_eq!(step(0, 5, true), 1);
        assert_eq!(step(4, 5, true), 4);
        assert_eq!(step(0, 5, false), 0);
        assert_eq!(step(3, 5, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// for any list, window and starting offset, the row asked for is fully inside the window afterwards (when the window can hold a row)
        #[test]
        fn the_selected_row_is_always_shown(n in 1usize..200, i in 0usize..200, off in 0i32..20000, view in 120i32..900) {
            let g = Geom { row: 54, row_h: 48, first: 28 };
            let i = i % n;
            let off = off.min(g.max_scroll(n, view));
            let new = g.scroll_to_show(i, off, view).clamp(0, g.max_scroll(n, view));
            let (top, bottom) = (g.top(i) - new, g.top(i) + g.row_h - new);
            prop_assert!(top >= 0 || i == 0, "row {} top {} (offset {} view {})", i, top, new, view);
            prop_assert!(bottom <= view || g.max_scroll(n, view) == new, "row {} bottom {} (offset {} view {})", i, bottom, new, view);
        }

        /// stepping never leaves the list
        #[test]
        fn stepping_stays_inside(n in 0usize..50, cur in 0usize..60, down in any::<bool>()) {
            let r = step(cur.min(n.saturating_sub(1)), n, down);
            prop_assert!(n == 0 && r == 0 || r < n);
        }
    }
}

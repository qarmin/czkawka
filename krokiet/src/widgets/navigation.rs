//! Selecting rows of a result list with the mouse and the keyboard, as Krokiet's `SelectableTableView` does: a click
//! selects one row, Ctrl+click flips one, Shift+click selects a range from the anchor; the arrows, Page Up and Down,
//! Home and End move the selection (with Shift they stretch it), Space flips the check of every selected row,
//! Enter opens the row and Ctrl+A selects every row. Group headers are never selected.

use zelazo::app::{Key, Modifiers};

use crate::widgets::table::TableRow;

/// Where the keyboard is in the list: the row the last move ended on, and the end a Shift range starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub last: Option<usize>,
    pub anchor: Option<usize>,
    /// Bumped by every keyboard move, so the list scrolls to `last` once per move and not again after the user scrolls.
    pub reveal: u64,
}

/// What a key in the list asks of the application beyond the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    Moved,
    Open(usize),
    Nothing,
}

/// The keys the list takes; everything else goes on to the rest of the window.
pub fn wants(key: Key, modifiers: Modifiers) -> bool {
    matches!(
        key,
        Key::Space | Key::Enter | Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Home | Key::End
    ) || (modifiers.ctrl && matches!(key, Key::Char('a' | 'A')))
}

fn select_only(rows: &mut [impl TableRow], index: usize) {
    for (at, row) in rows.iter_mut().enumerate() {
        let on = at == index && !row.is_header();
        row.set_selected(on);
    }
}

fn select_range(rows: &mut [impl TableRow], from: usize, to: usize) {
    let range = from.min(to)..=from.max(to);
    for (at, row) in rows.iter_mut().enumerate() {
        let on = !row.is_header() && range.contains(&at);
        row.set_selected(on);
    }
}

impl Navigation {
    pub fn click(&mut self, rows: &mut [impl TableRow], index: usize, modifiers: Modifiers) {
        if rows.get(index).is_none_or(super::table::TableRow::is_header) {
            return;
        }
        if modifiers.ctrl {
            self.anchor = Some(index);
            if let Some(row) = rows.get_mut(index) {
                let on = !row.is_selected();
                row.set_selected(on);
            }
        } else if modifiers.shift {
            let anchor = *self.anchor.get_or_insert(index);
            select_range(rows, anchor, index);
        } else {
            self.anchor = Some(index);
            select_only(rows, index);
        }
        self.last = Some(index);
    }

    /// `page` is how many rows the list shows at once, what Page Up and Down jump.
    pub fn key(&mut self, rows: &mut [impl TableRow], key: Key, modifiers: Modifiers, page: usize) -> KeyOutcome {
        match key {
            Key::Space => {
                for row in rows.iter_mut().filter(|row| row.is_selected()) {
                    let on = !row.is_checked();
                    row.set_checked(on);
                }
                KeyOutcome::Nothing
            }
            Key::Enter => self.last.map_or(KeyOutcome::Nothing, KeyOutcome::Open),
            Key::Char('a' | 'A') if modifiers.ctrl => {
                for row in rows.iter_mut() {
                    let on = !row.is_header();
                    row.set_selected(on);
                }
                KeyOutcome::Nothing
            }
            Key::Up => self.jump(rows, -1, modifiers),
            Key::Down => self.jump(rows, 1, modifiers),
            Key::PageUp => self.jump(rows, -(page.max(1) as isize), modifiers),
            Key::PageDown => self.jump(rows, page.max(1) as isize, modifiers),
            Key::Home => self.jump(rows, -(rows.len() as isize), modifiers),
            Key::End => self.jump(rows, rows.len() as isize, modifiers),
            _ => KeyOutcome::Nothing,
        }
    }

    /// Moves by `by` rows; a header it lands on is stepped over in the same direction (at the top, down to the first
    /// file), as the original does.
    fn jump(&mut self, rows: &mut [impl TableRow], by: isize, modifiers: Modifiers) -> KeyOutcome {
        let (Some(last), Some(end)) = (self.last, rows.len().checked_sub(1)) else {
            return KeyOutcome::Nothing;
        };
        let mut to = last.saturating_add_signed(by).min(end);
        if rows.get(to).is_some_and(super::table::TableRow::is_header) {
            to = match (by < 0, to) {
                (true, 0) => 1,
                (true, _) => to - 1,
                (false, _) => (to + 1).min(end),
            };
        }
        if rows.get(to).is_none_or(super::table::TableRow::is_header) {
            return KeyOutcome::Nothing;
        }
        if !modifiers.shift {
            self.anchor = Some(to);
        }
        select_range(rows, self.anchor.unwrap_or(to), to);
        self.last = Some(to);
        self.reveal += 1;
        KeyOutcome::Moved
    }

    /// The scroll offset that brings row `index` into a list `viewport` high, 10 px from the edge it comes in at;
    /// `scrolled` when it is already in view.
    pub fn reveal_offset(index: usize, row: f64, viewport: f64, scrolled: f64) -> f64 {
        let (top, bottom) = (index as f64 * row, (index + 1) as f64 * row);
        if top < scrolled {
            (top - 10.0).max(0.0)
        } else if bottom > scrolled + viewport {
            bottom - viewport + 10.0
        } else {
            scrolled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::table::tests::TestRow;

    fn rows() -> Vec<TestRow> {
        [true, false, false, true, false, false].map(TestRow::new).to_vec()
    }

    fn selected(rows: &[TestRow]) -> Vec<usize> {
        rows.iter()
            .enumerate()
            .filter(|(_, row)| row.selected)
            .map(|(at, _)| at)
            .collect()
    }

    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };

    #[test]
    fn clicks_select_one_flip_one_or_a_range_without_headers() {
        let (mut rows, mut nav) = (rows(), Navigation::default());
        nav.click(&mut rows, 1, Modifiers::NONE);
        nav.click(&mut rows, 5, SHIFT);
        assert_eq!(selected(&rows), [1, 2, 4, 5]);
        nav.click(&mut rows, 2, CTRL);
        assert_eq!(selected(&rows), [1, 4, 5]);
        nav.click(&mut rows, 3, Modifiers::NONE);
        assert_eq!(selected(&rows), [1, 4, 5], "a header is not selectable");
    }

    #[test]
    fn arrows_step_over_headers_and_shift_stretches_the_range() {
        let (mut rows, mut nav) = (rows(), Navigation::default());
        assert_eq!(
            nav.key(&mut rows, Key::Down, Modifiers::NONE, 3),
            KeyOutcome::Nothing,
            "nothing chosen yet"
        );
        nav.click(&mut rows, 2, Modifiers::NONE);
        nav.key(&mut rows, Key::Down, Modifiers::NONE, 3);
        assert_eq!(selected(&rows), [4]);
        nav.key(&mut rows, Key::Home, SHIFT, 3);
        assert_eq!(selected(&rows), [1, 2, 4]);
        nav.key(&mut rows, Key::End, Modifiers::NONE, 3);
        assert_eq!((selected(&rows), nav.reveal), (vec![5], 3));
    }

    #[test]
    fn space_flips_checks_of_the_selection_and_ctrl_a_selects_all_files() {
        let (mut rows, mut nav) = (rows(), Navigation::default());
        nav.click(&mut rows, 1, Modifiers::NONE);
        nav.click(&mut rows, 2, SHIFT);
        nav.key(&mut rows, Key::Space, Modifiers::NONE, 3);
        assert_eq!(rows.iter().filter(|row| row.checked).count(), 2);
        assert_eq!(nav.key(&mut rows, Key::Enter, Modifiers::NONE, 3), KeyOutcome::Open(2));
        nav.key(&mut rows, Key::Char('a'), CTRL, 3);
        assert_eq!(selected(&rows), [1, 2, 4, 5]);
        assert_eq!(
            rows.iter().filter(|row| row.checked).count(),
            2,
            "checks stay as they were"
        );
    }

    #[test]
    fn revealing_scrolls_only_when_the_row_is_out_of_view() {
        assert!((Navigation::reveal_offset(2, 23.0, 230.0, 0.0) - 0.0).abs() < f64::EPSILON);
        assert!((Navigation::reveal_offset(20, 23.0, 230.0, 0.0) - (21.0 * 23.0 - 220.0)).abs() < 1e-9);
        assert!((Navigation::reveal_offset(1, 23.0, 230.0, 200.0) - 13.0).abs() < 1e-9);
    }
}

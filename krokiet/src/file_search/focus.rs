/// Above this many highlighted rows their positions are no longer listed and the whole list is repainted instead, like `SelectionData` of the other tools.
pub(super) const FOCUS_LIST_LIMIT: usize = 1000;

/// Which rows have to be repainted after a change of the highlight.
pub(super) enum Repaint {
    Rows(Vec<usize>),
    Everything,
}

/// Highlighted rows (the blue selection of a click, Shift and Ctrl), separate from the checked checkboxes.
/// Positions are rows of the shown list, so the highlight is cleared whenever the list is rebuilt.
#[derive(Default)]
pub(super) struct Focus {
    flags: Vec<bool>,
    /// Positions of the highlighted rows, kept only while there are at most `FOCUS_LIST_LIMIT` of them.
    rows: Vec<usize>,
    exceeded_limit: bool,
    anchor: Option<usize>,
}

impl Focus {
    pub(super) fn reset(&mut self, rows: usize) {
        self.flags.clear();
        self.flags.resize(rows, false);
        self.rows.clear();
        self.exceeded_limit = false;
        self.anchor = None;
    }

    pub(super) fn is_focused(&self, row: usize) -> bool {
        self.flags.get(row).copied().unwrap_or(false)
    }

    /// Positions of the highlighted rows, `None` when there are too many to list them.
    pub(super) fn listed_rows(&self) -> Option<&[usize]> {
        (!self.exceeded_limit).then_some(self.rows.as_slice())
    }

    #[cfg(test)]
    pub(super) fn flags(&self) -> &[bool] {
        &self.flags
    }

    pub(super) fn replace_with_row(&mut self, row: usize) -> Repaint {
        if row >= self.flags.len() {
            return Repaint::Rows(Vec::new());
        }
        let old = self.clear();
        self.flags[row] = true;
        self.rows.push(row);
        self.anchor = Some(row);
        match old {
            Some(mut rows) => {
                rows.push(row);
                Repaint::Rows(rows)
            }
            None => Repaint::Everything,
        }
    }

    pub(super) fn toggle_row(&mut self, row: usize) -> Repaint {
        let Some(flag) = self.flags.get_mut(row) else {
            return Repaint::Rows(Vec::new());
        };
        *flag = !*flag;
        let now_focused = *flag;
        self.anchor = Some(row);
        if !self.exceeded_limit {
            if now_focused {
                if self.rows.len() < FOCUS_LIST_LIMIT {
                    self.rows.push(row);
                } else {
                    self.rows.clear();
                    self.exceeded_limit = true;
                }
            } else {
                self.rows.retain(|&listed| listed != row);
            }
        }
        Repaint::Rows(vec![row])
    }

    /// Highlights `anchor..=row` and nothing else; the anchor stays where the last plain click or Ctrl click was.
    pub(super) fn replace_with_range(&mut self, row: usize) -> Repaint {
        let anchor = self.anchor.unwrap_or(row).min(self.flags.len().saturating_sub(1));
        let (from, to) = (anchor.min(row), anchor.max(row).min(self.flags.len().saturating_sub(1)));
        if self.flags.is_empty() {
            return Repaint::Rows(Vec::new());
        }
        let old = self.clear();
        let length = to - from + 1;
        self.flags[from..=to].fill(true);
        self.anchor = Some(anchor);
        if length > FOCUS_LIST_LIMIT {
            self.exceeded_limit = true;
            return Repaint::Everything;
        }
        self.rows.extend(from..=to);
        match old {
            Some(mut rows) => {
                rows.extend(from..=to);
                Repaint::Rows(rows)
            }
            None => Repaint::Everything,
        }
    }

    pub(super) fn focus_all(&mut self) -> Repaint {
        self.flags.fill(true);
        self.rows.clear();
        self.exceeded_limit = self.flags.len() > FOCUS_LIST_LIMIT;
        if !self.exceeded_limit {
            self.rows.extend(0..self.flags.len());
        }
        Repaint::Everything
    }

    /// Clears the highlight; returns the rows that were highlighted, or `None` when they were too many to list.
    fn clear(&mut self) -> Option<Vec<usize>> {
        if self.exceeded_limit {
            self.flags.fill(false);
            self.exceeded_limit = false;
            return None;
        }
        let rows = std::mem::take(&mut self.rows);
        for &row in &rows {
            self.flags[row] = false;
        }
        Some(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::{FOCUS_LIST_LIMIT, Focus, Repaint};

    fn focused(focus: &Focus) -> Vec<usize> {
        (0..focus.flags().len()).filter(|&row| focus.is_focused(row)).collect()
    }

    fn focus_of(rows: usize) -> Focus {
        let mut focus = Focus::default();
        focus.reset(rows);
        focus
    }

    #[test]
    fn click_ctrl_click_and_range() {
        let mut focus = focus_of(8);

        focus.replace_with_row(1);
        assert_eq!(focused(&focus), [1]);
        focus.replace_with_range(4);
        assert_eq!(focused(&focus), [1, 2, 3, 4]);
        focus.toggle_row(2);
        assert_eq!(focused(&focus), [1, 3, 4]);
        focus.replace_with_row(7);
        assert_eq!(focused(&focus), [7]);
        assert_eq!(focus.listed_rows(), Some(&[7][..]));
    }

    #[test]
    fn a_plain_click_repaints_only_the_old_and_the_new_row() {
        let mut focus = focus_of(100);
        focus.replace_with_row(3);

        let Repaint::Rows(rows) = focus.replace_with_row(40) else {
            panic!("a single highlighted row must not repaint everything");
        };
        assert_eq!(rows, [3, 40]);
    }

    #[test]
    fn many_rows_are_not_listed() {
        let mut focus = focus_of(FOCUS_LIST_LIMIT * 3);

        assert!(matches!(focus.focus_all(), Repaint::Everything));
        assert_eq!(focus.listed_rows(), None);
        assert!(matches!(focus.replace_with_row(5), Repaint::Everything));
        assert_eq!(focused(&focus), [5]);
        assert_eq!(focus.listed_rows(), Some(&[5][..]));
    }

    #[test]
    fn a_big_range_is_highlighted_without_listing_it() {
        let mut focus = focus_of(FOCUS_LIST_LIMIT * 3);
        focus.replace_with_row(0);

        assert!(matches!(
            focus.replace_with_range(FOCUS_LIST_LIMIT * 2),
            Repaint::Everything
        ));
        assert_eq!(focus.listed_rows(), None);
        assert_eq!(focused(&focus).len(), FOCUS_LIST_LIMIT * 2 + 1);
    }
}

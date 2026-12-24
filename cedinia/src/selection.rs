//! The ways to check files in a result list: the choices of the selection sheet.

use std::collections::HashSet;

use crate::{
    data::{Row, Tool},
    i18n::{ids, tr},
    state::ToolState,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    All,
    Invert,
    /// Every file of a group but the first one.
    ExceptOne,
    ExceptLargest,
    ExceptSmallest,
    Largest,
    Smallest,
    ExceptHighestResolution,
    ExceptLowestResolution,
    HighestResolution,
    LowestResolution,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeselectMode {
    All,
    /// Leaves one checked file in every group that has several.
    ExceptOne,
}

impl DeselectMode {
    pub fn label(self) -> String {
        tr(match self {
            Self::All => ids::DESELECT_ALL,
            Self::ExceptOne => ids::DESELECT_EXCEPT_ONE,
        })
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::ExceptOne => "except-one",
        }
    }

    pub fn of(tool: Tool) -> Vec<Self> {
        if tool.grouped() {
            vec![Self::All, Self::ExceptOne]
        } else {
            vec![Self::All]
        }
    }
}

#[derive(Clone, Copy)]
enum Measure {
    Size,
    Pixels,
}

/// Which file of a group the mode looks at, and whether it is the one left unchecked.
struct Extreme {
    measure: Measure,
    largest: bool,
    keep: bool,
}

impl SelectMode {
    pub fn label(self) -> String {
        tr(match self {
            Self::All => ids::SELECT_ALL,
            Self::Invert => ids::INVERT_SELECTION,
            Self::ExceptOne => ids::SELECT_EXCEPT_ONE,
            Self::ExceptLargest => ids::SELECT_EXCEPT_LARGEST,
            Self::ExceptSmallest => ids::SELECT_EXCEPT_SMALLEST,
            Self::Largest => ids::SELECT_LARGEST,
            Self::Smallest => ids::SELECT_SMALLEST,
            Self::ExceptHighestResolution => ids::SELECT_EXCEPT_HIGHEST_RES,
            Self::ExceptLowestResolution => ids::SELECT_EXCEPT_LOWEST_RES,
            Self::HighestResolution => ids::SELECT_HIGHEST_RES,
            Self::LowestResolution => ids::SELECT_LOWEST_RES,
        })
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Invert => "invert",
            Self::ExceptOne => "except-one",
            Self::ExceptLargest => "except-largest",
            Self::ExceptSmallest => "except-smallest",
            Self::Largest => "largest",
            Self::Smallest => "smallest",
            Self::ExceptHighestResolution => "except-highest-resolution",
            Self::ExceptLowestResolution => "except-lowest-resolution",
            Self::HighestResolution => "highest-resolution",
            Self::LowestResolution => "lowest-resolution",
        }
    }

    /// The modes the sheet of a tool offers.
    pub fn of(tool: Tool) -> Vec<Self> {
        let mut modes = vec![Self::All];
        if tool.grouped() {
            modes.push(Self::ExceptOne);
        }
        if tool.compares_sizes() {
            modes.extend([Self::ExceptLargest, Self::ExceptSmallest, Self::Largest, Self::Smallest]);
        }
        if tool.compares_resolutions() {
            modes.extend([
                Self::ExceptHighestResolution,
                Self::ExceptLowestResolution,
                Self::HighestResolution,
                Self::LowestResolution,
            ]);
        }
        modes.push(Self::Invert);
        modes
    }

    const fn extreme(self) -> Option<Extreme> {
        let (measure, largest, keep) = match self {
            Self::ExceptLargest => (Measure::Size, true, true),
            Self::ExceptSmallest => (Measure::Size, false, true),
            Self::Largest => (Measure::Size, true, false),
            Self::Smallest => (Measure::Size, false, false),
            Self::ExceptHighestResolution => (Measure::Pixels, true, true),
            Self::ExceptLowestResolution => (Measure::Pixels, false, true),
            Self::HighestResolution => (Measure::Pixels, true, false),
            Self::LowestResolution => (Measure::Pixels, false, false),
            Self::All | Self::Invert | Self::ExceptOne => return None,
        };
        Some(Extreme { measure, largest, keep })
    }
}

impl ToolState {
    pub fn deselect(&mut self, mode: DeselectMode) {
        match mode {
            DeselectMode::All => self.checked.clear(),
            DeselectMode::ExceptOne => {
                let mut kept_in_group = false;
                for row in &self.rows {
                    if row.header {
                        kept_in_group = false;
                    } else if self.checked.contains(&row.path) {
                        if kept_in_group {
                            self.checked.remove(&row.path);
                        }
                        kept_in_group = true;
                    }
                }
            }
        }
    }

    pub fn select_mode(&mut self, mode: SelectMode, grouped: bool) {
        match mode {
            SelectMode::All => self.select(false),
            SelectMode::ExceptOne => self.select(grouped),
            SelectMode::Invert => {
                let all: HashSet<String> = self
                    .rows
                    .iter()
                    .filter(|row| row.selectable())
                    .map(|row| row.path.clone())
                    .collect();
                self.checked = all.difference(&self.checked).cloned().collect();
            }
            _ => {
                if let Some(extreme) = mode.extreme() {
                    self.select_extreme(&extreme);
                }
            }
        }
    }

    fn select_extreme(&mut self, extreme: &Extreme) {
        let mut groups: Vec<Vec<&Row>> = Vec::new();
        for row in &self.rows {
            if row.header || groups.is_empty() {
                groups.push(Vec::new());
            }
            if row.selectable()
                && let Some(group) = groups.last_mut()
            {
                group.push(row);
            }
        }
        let value = |row: &&Row| match extreme.measure {
            Measure::Size => row.size,
            Measure::Pixels => row.pixels,
        };
        let mut checked = HashSet::new();
        for group in &groups {
            let pick = if extreme.largest {
                group.iter().max_by_key(|row| value(row))
            } else {
                group.iter().min_by_key(|row| value(row))
            };
            let picked = pick.map(|row| &row.path);
            for row in group {
                if (Some(&row.path) == picked) != extreme.keep {
                    checked.insert(row.path.clone());
                }
            }
        }
        self.checked = checked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> Row {
        Row::file(path.into(), path.into(), String::new())
    }

    #[test]
    fn all_except_one_keeps_the_first_file_that_is_not_a_reference() {
        let mut state = ToolState {
            rows: vec![Row::header("group"), file("ref").with_reference(), file("a"), file("b")],
            ..ToolState::default()
        };
        state.select(true);
        assert_eq!(state.checked, HashSet::from(["b".to_string()]));
    }
}

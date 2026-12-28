use slint::{ComponentHandle, Model};

use crate::{
    ExternalProgram, ExternalProgramFiles, GuiState, MainWindow, Settings, ShortcutConflict, ShortcutLabel,
    external_program_command::has_program, shortcut::Shortcut,
};

pub(crate) const DEFAULT_MENU_KEY: &str = "F8";

/// Shortcut that a program really has: the chosen one, or the first free digit.
#[derive(Clone, Debug, Default, PartialEq)]
struct ProgramShortcut {
    shortcut: Option<Shortcut>,
    conflict: ShortcutConflict,
}

// Shortcuts used without the list have to share the keyboard with the results and with the key of the list
struct Occupied<'a> {
    direct: bool,
    menu_key: &'a Shortcut,
}

impl Occupied<'_> {
    fn conflict(&self, shortcut: &Shortcut) -> ShortcutConflict {
        if !self.direct {
            ShortcutConflict::None
        } else if shortcut == self.menu_key {
            ShortcutConflict::Full
        } else {
            conflict_with_results(shortcut)
        }
    }
}

// The same keys as in `pressed_key` in selectable_tree_view.slint
fn conflict_with_results(shortcut: &Shortcut) -> ShortcutConflict {
    let select_all = Shortcut {
        ctrl: true,
        key: "A".to_string(),
        ..Default::default()
    };
    let keys = ["Space", "ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End"];
    if *shortcut == select_all || keys.contains(&shortcut.key.as_str()) {
        ShortcutConflict::Full
    } else if shortcut.key == "Enter" {
        // Opens one file, while the other keys work on all highlighted rows
        ShortcutConflict::OneRow
    } else {
        ShortcutConflict::None
    }
}

// 1 to 9, then 0, then the same with modifiers
fn automatic_shortcuts() -> impl Iterator<Item = Shortcut> {
    let (ctrl, alt, shift) = (1, 2, 4);
    [
        0,
        alt,
        ctrl,
        shift,
        ctrl | alt,
        alt | shift,
        ctrl | shift,
        ctrl | alt | shift,
    ]
    .into_iter()
    .flat_map(move |modifiers| {
        (1..=10).map(move |number| Shortcut {
            meta: false,
            ctrl: modifiers & ctrl != 0,
            alt: modifiers & alt != 0,
            shift: modifiers & shift != 0,
            key: (number % 10).to_string(),
        })
    })
}

// Programs for images and for videos are never in the same list
fn can_open_same_files(first: ExternalProgramFiles, second: ExternalProgramFiles) -> bool {
    first == second || first == ExternalProgramFiles::Any || second == ExternalProgramFiles::Any
}

fn assign_shortcuts(programs: &[ExternalProgram], occupied: &Occupied<'_>) -> Vec<ProgramShortcut> {
    let chosen = programs
        .iter()
        .map(|program| Shortcut::parse(&program.shortcut).filter(|_| has_program(&program.command)))
        .collect::<Vec<_>>();
    let mut result: Vec<ProgramShortcut> = Vec::with_capacity(programs.len());
    for (idx, program) in programs.iter().enumerate() {
        let same_files = |other: usize| can_open_same_files(program.files, programs[other].files);
        let assigned = if let Some(shortcut) = &chosen[idx] {
            let taken = (0..idx).any(|other| same_files(other) && chosen[other].as_ref() == Some(shortcut));
            ProgramShortcut {
                conflict: if taken {
                    ShortcutConflict::Full
                } else {
                    occupied.conflict(shortcut)
                },
                shortcut: Some(shortcut.clone()),
            }
        } else if has_program(&program.command) {
            let is_free = |shortcut: &Shortcut| {
                let in_chosen = |other: usize| chosen[other].as_ref() == Some(shortcut);
                let in_assigned = |other: usize| {
                    result
                        .get(other)
                        .is_some_and(|assigned| assigned.shortcut.as_ref() == Some(shortcut))
                };
                occupied.conflict(shortcut) == ShortcutConflict::None
                    && !(0..programs.len()).any(|other| same_files(other) && (in_chosen(other) || in_assigned(other)))
            };
            ProgramShortcut {
                shortcut: automatic_shortcuts().find(is_free),
                conflict: ShortcutConflict::None,
            }
        } else {
            ProgramShortcut::default()
        };
        result.push(assigned);
    }
    result
}

pub(crate) fn menu_key(app: &MainWindow) -> Shortcut {
    let text = app.global::<Settings>().get_external_programs_menu_key();
    Shortcut::parse(&text)
        .or_else(|| Shortcut::parse(DEFAULT_MENU_KEY))
        .unwrap_or_default()
}

/// Shortcut of the key press that is being handled.
pub(crate) fn pressed_shortcut(app: &MainWindow) -> Option<Shortcut> {
    Shortcut::parse(&app.global::<GuiState>().get_pressed_shortcut())
}

/// Needed after every change of programs, because an automatic shortcut depends on all of them.
pub(crate) fn refresh_shortcuts(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let menu_key = menu_key(app);
    settings.set_external_programs_menu_key_label(menu_key.label());
    settings.set_external_programs_menu_key_conflict(conflict_with_results(&menu_key));

    let model = settings.get_external_programs();
    let occupied = Occupied {
        direct: settings.get_external_programs_direct_shortcuts(),
        menu_key: &menu_key,
    };
    let shortcuts = assign_shortcuts(&model.iter().collect::<Vec<_>>(), &occupied);
    for (idx, (mut program, assigned)) in model.iter().zip(shortcuts).enumerate() {
        let label = assigned
            .shortcut
            .as_ref()
            .map_or_else(ShortcutLabel::default, Shortcut::label);
        let active = assigned.shortcut.map_or_default(|shortcut| shortcut.to_string());
        if program.active_shortcut == active.as_str()
            && program.shortcut_label == label
            && program.shortcut_conflict == assigned.conflict
        {
            continue;
        }
        program.active_shortcut = active.into();
        program.shortcut_label = label;
        program.shortcut_conflict = assigned.conflict;
        model.set_row_data(idx, program);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(files: ExternalProgramFiles, shortcut: &str) -> ExternalProgram {
        ExternalProgram {
            command: "tool".into(),
            files,
            shortcut: shortcut.into(),
            ..Default::default()
        }
    }

    // Shortcuts with ! after the ones that do not work and ? after the ones that need more rows
    fn assigned(programs: &[ExternalProgram], direct: bool) -> Vec<String> {
        let menu_key = Shortcut::parse("2").unwrap();
        let occupied = Occupied {
            direct,
            menu_key: &menu_key,
        };
        assign_shortcuts(programs, &occupied)
            .into_iter()
            .map(|program| {
                let conflict = match program.conflict {
                    ShortcutConflict::None => "",
                    ShortcutConflict::OneRow => "?",
                    ShortcutConflict::Full => "!",
                };
                format!("{}{conflict}", program.shortcut.unwrap_or_default())
            })
            .collect()
    }

    #[test]
    fn digits_repeat_with_modifiers() {
        let shortcuts = automatic_shortcuts()
            .map(|shortcut| shortcut.to_string())
            .collect::<Vec<_>>();
        assert_eq!(shortcuts.len(), 80);
        for (number, expected) in [
            (1, "1"),
            (10, "0"),
            (11, "Alt+1"),
            (20, "Alt+0"),
            (21, "Ctrl+1"),
            (31, "Shift+1"),
            (41, "Ctrl+Alt+1"),
            (51, "Alt+Shift+1"),
            (61, "Ctrl+Shift+1"),
            (80, "Ctrl+Alt+Shift+0"),
        ] {
            assert_eq!(shortcuts[number - 1], expected);
        }
    }

    #[test]
    fn only_programs_for_other_files_share_shortcuts() {
        let programs = [
            program(ExternalProgramFiles::Images, ""),
            program(ExternalProgramFiles::Videos, ""),
            program(ExternalProgramFiles::Images, ""),
            program(ExternalProgramFiles::Any, ""),
        ];
        assert_eq!(assigned(&programs, false), ["1", "1", "2", "3"]);
    }

    #[test]
    fn chosen_shortcuts_are_not_given_to_other_programs() {
        let programs = [
            program(ExternalProgramFiles::Any, ""),
            program(ExternalProgramFiles::Images, "1"),
            program(ExternalProgramFiles::Videos, "1"),
            program(ExternalProgramFiles::Images, "1"),
            program(ExternalProgramFiles::Any, "broken+"),
        ];
        assert_eq!(assigned(&programs, false), ["2", "1", "1", "1!", "broken+"]);
    }

    #[test]
    fn keys_of_results_can_be_used_only_in_the_list() {
        let programs = [
            program(ExternalProgramFiles::Any, "Space"),
            program(ExternalProgramFiles::Any, "Ctrl+A"),
            program(ExternalProgramFiles::Any, "2"),
            program(ExternalProgramFiles::Any, "A"),
            program(ExternalProgramFiles::Any, ""),
            program(ExternalProgramFiles::Any, ""),
        ];
        assert_eq!(assigned(&programs, false), ["Space", "Ctrl+A", "2", "A", "1", "3"]);
        assert_eq!(assigned(&programs, true), ["Space!", "Ctrl+A!", "2!", "A", "1", "3"]);
        assert_eq!(assigned(&programs[4..], true), ["1", "3"]);
    }

    #[test]
    fn enter_conflicts_only_for_one_row() {
        let programs = [
            program(ExternalProgramFiles::Images, "Enter"),
            program(ExternalProgramFiles::Videos, "Enter"),
            program(ExternalProgramFiles::Any, "Enter"),
            program(ExternalProgramFiles::Any, "Ctrl+Enter"),
        ];
        assert_eq!(assigned(&programs, false), ["Enter", "Enter", "Enter!", "Ctrl+Enter"]);
        assert_eq!(assigned(&programs, true), ["Enter?", "Enter?", "Enter!", "Ctrl+Enter?"]);
    }

    #[test]
    fn empty_rows_have_no_shortcut() {
        let mut empty = program(ExternalProgramFiles::Any, "1");
        empty.command = " ".into();
        assert_eq!(
            assigned(&[empty, program(ExternalProgramFiles::Any, "")], false),
            ["", "1"]
        );
    }
}

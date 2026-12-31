//! Layout of every window, popup and combo box list: what zelazo reports (`assert_clean`) and what it does not, a node cut
//! off at the side by a box that clips.

mod common;

use common::{POPUPS, SIZES, problems, with_popup};
use krokiet::{Bottom, Krokiet, Msg, Popup, Screen, data::Tool, harness, settings::Section, still, widgets};

fn report(found: &[String]) {
    assert!(found.is_empty(), "{} problems:\n{}", found.len(), found.join("\n"));
}

/// Every popup of `tool`, in every size: the popup itself and each combo box list in it. One test per tool, so `nextest`
/// runs them in separate processes at once: every popup is thousands of windows in all.
fn every_popup_of_tool_is_clean_and_whole(tool: Tool) {
    let (mut found, mut opened) = (Vec::new(), 0);
    for popup in POPUPS {
        for size in SIZES {
            let (more, lists) = problems(
                &|| with_popup(tool, popup, size),
                &format!("{tool:?} {popup:?} at {size:?}"),
            );
            found.extend(more);
            opened += lists;
        }
    }
    report(&found);
    assert!(
        opened > MIN_OPENED_LISTS,
        "only {opened} combo box lists were opened, the popups no longer have their combo boxes"
    );
}

const MIN_OPENED_LISTS: usize = 3;

macro_rules! popup_tests {
    ($($name:ident: $tool:expr),* $(,)?) => {
        $(#[test] fn $name() { every_popup_of_tool_is_clean_and_whole($tool); })*
    };
}

popup_tests! {
    every_popup_of_duplicate_files_is_clean_and_whole: Tool::DuplicateFiles,
    every_popup_of_empty_folders_is_clean_and_whole: Tool::EmptyFolders,
    every_popup_of_big_files_is_clean_and_whole: Tool::BigFiles,
    every_popup_of_empty_files_is_clean_and_whole: Tool::EmptyFiles,
    every_popup_of_temporary_files_is_clean_and_whole: Tool::TemporaryFiles,
    every_popup_of_similar_images_is_clean_and_whole: Tool::SimilarImages,
    every_popup_of_similar_videos_is_clean_and_whole: Tool::SimilarVideos,
    every_popup_of_music_duplicates_is_clean_and_whole: Tool::MusicDuplicates,
    every_popup_of_invalid_symlinks_is_clean_and_whole: Tool::InvalidSymlinks,
    every_popup_of_broken_files_is_clean_and_whole: Tool::BrokenFiles,
    every_popup_of_bad_extensions_is_clean_and_whole: Tool::BadExtensions,
    every_popup_of_bad_names_is_clean_and_whole: Tool::BadNames,
    every_popup_of_exif_remover_is_clean_and_whole: Tool::ExifRemover,
    every_popup_of_video_optimizer_is_clean_and_whole: Tool::VideoOptimizer,
    every_popup_of_disk_usage_is_clean_and_whole: Tool::DiskUsage,
    every_popup_of_file_search_is_clean_and_whole: Tool::FileSearch,
}

/// The popups that need more than a message to open: a path to type, a row to rename, a menu at a point, a name to ask.
#[test]
fn the_popups_with_a_parameter_are_clean_and_whole() {
    use krokiet::scope_ui::NameAction;
    let popups = [
        Popup::ManualPath(true),
        Popup::ManualPath(false),
        Popup::RenameFile(0),
        Popup::Context {
            row: 1,
            x: 300.0,
            y: 200.0,
        },
        Popup::Context {
            row: 1,
            x: 1090.0,
            y: 750.0,
        },
        Popup::FolderSetName(NameAction::New),
        Popup::FolderSetName(NameAction::SaveForTool),
        Popup::DeleteFolderSet,
    ];
    let mut found = Vec::new();
    for tool in [
        Tool::DuplicateFiles,
        Tool::BrokenFiles,
        Tool::BadExtensions,
        Tool::EmptyFolders,
    ] {
        for popup in popups {
            for size in SIZES {
                found.extend(
                    problems(
                        &|| with_popup(tool, popup, size),
                        &format!("{tool:?} {popup:?} at {size:?}"),
                    )
                    .0,
                );
            }
        }
    }
    report(&found);
}

/// Every section of the settings, with every combo box list in it, in every size.
#[test]
fn every_settings_section_is_clean_and_whole() {
    let mut found = Vec::new();
    for &section in Section::ALL {
        for size in SIZES {
            let build = || {
                let mut h = harness(still(Tool::DuplicateFiles), size);
                h.send(Msg::Open(Popup::Settings));
                h.send(Msg::Section(section));
                h
            };
            found.extend(problems(&build, &format!("settings {section:?} at {size:?}")).0);
        }
    }
    report(&found);
}

/// Every popup in the light theme, which has its own colors and so its own contrast problems.
#[test]
fn the_popups_are_clean_in_the_light_theme() {
    let mut found = Vec::new();
    for popup in POPUPS {
        let build = || {
            let mut h = with_popup(Tool::BrokenFiles, popup, (1100, 760));
            h.set_theme(widgets::theme(false));
            h
        };
        found.extend(problems(&build, &format!("{popup:?} in the light theme")).0);
    }
    report(&found);
}

/// Find references while it works (searching, then reading) and after it, with a note in the idle popup.
#[test]
fn the_find_references_popup_is_clean_in_every_phase() {
    use czkawka_core::common::progress_data::{ProgressData, ToolStage};
    use krokiet::backend::action_run::ActionRun;
    let phases = [
        ProgressData::new(ToolStage::ListingVideoReferences, 0, 0),
        {
            let mut data = ProgressData::new(ToolStage::ListingVideoReferences, 0, 0);
            data.entries_checked = 123_456;
            data.entries_to_check = 7_890;
            data
        },
        {
            let mut data = ProgressData::new(ToolStage::CollectingVideoReferences, 5_000, 40 << 30);
            data.entries_checked = 1_234;
            data.bytes_checked = 9 << 30;
            data
        },
    ];
    let mut found = Vec::new();
    for size in SIZES {
        for (index, data) in phases.iter().enumerate() {
            let build = || {
                let mut app = still(Tool::BrokenFiles);
                let run = ActionRun::with_stage(1, ToolStage::ListingVideoReferences);
                run.publish(*data);
                app.action = Some(run);
                app.popup = Some(Popup::References);
                harness(app, size)
            };
            found.extend(problems(&build, &format!("references phase {index} at {size:?}")).0);
        }
        let build = || {
            let mut app = still(Tool::BrokenFiles);
            app.reference_profiles = 3592;
            app.reference_note = "Done, remembered camera profiles: 2048\n1456 profiles did not fit in the limit and were not kept, raise the limit and search again".to_owned();
            app.popup = Some(Popup::References);
            harness(app, size)
        };
        found.extend(problems(&build, &format!("references with a note at {size:?}")).0);
    }
    report(&found);
}

/// The bottom panels, a running scan and a running action, on every tool, in every size.
#[test]
fn the_panels_and_running_work_are_clean_and_whole() {
    use czkawka_core::common::progress_data::ToolStage;
    use krokiet::backend::action_run::ActionRun;
    let mut found = Vec::new();
    for tool in Tool::ALL {
        for size in SIZES {
            for bottom in [Bottom::Directories, Bottom::Messages, Bottom::Hidden] {
                let build = || {
                    let mut h = harness(still(tool), size);
                    h.send(Msg::Bottom(bottom));
                    h
                };
                found.extend(problems(&build, &format!("{tool:?} {bottom:?} at {size:?}")).0);
            }
            let acting = || {
                let mut app = still(tool);
                let run = ActionRun::with_stage(10, ToolStage::DeletingFiles);
                run.begin();
                app.action = Some(run);
                harness(app, size)
            };
            found.extend(problems(&acting, &format!("{tool:?} acting at {size:?}")).0);
            let scanning = || {
                let mut h = harness(Krokiet::mock(), size);
                h.send(Msg::Show(Screen::Tool(tool)));
                h.send(Msg::Scan);
                h.advance(300);
                h
            };
            found.extend(problems(&scanning, &format!("{tool:?} scanning at {size:?}")).0);
        }
    }
    report(&found);
}

/// The About page and the whole window in every size, which `every_state_is_clean_*` only does for two of them.
#[test]
fn every_tool_and_the_about_page_are_whole_in_every_size() {
    let mut found = Vec::new();
    for size in SIZES {
        for tool in Tool::ALL {
            found.extend(problems(&|| harness(still(tool), size), &format!("{tool:?} at {size:?}")).0);
        }
        let about = || {
            let mut h = harness(Krokiet::mock(), size);
            h.send(Msg::Show(Screen::About));
            h
        };
        found.extend(problems(&about, &format!("About at {size:?}")).0);
    }
    report(&found);
}

/// Every state of the screenshots, in every size and with every combo box list in it opened.
#[test]
fn every_state_is_whole_with_its_combo_lists() {
    let mut found = Vec::new();
    for state in krokiet::states::State::ALL {
        for size in SIZES {
            found.extend(problems(&|| harness(state.build(), size), &format!("{state:?} at {size:?}")).0);
        }
    }
    report(&found);
}

#[test]
fn the_summary_can_be_selected_with_the_mouse_and_copied() {
    use zelazo::app::{Key, Modifiers};
    let mut h = harness(still(Tool::DuplicateFiles), (1100, 760));
    let rect = h.rect("summary").unwrap();
    let y = rect.y + rect.height / 2.0;
    h.press_down((rect.x + 20.0, y)).unwrap();
    h.drag_to(rect.x + 170.0, y).unwrap();
    h.release((rect.x + 170.0, y)).unwrap();
    h.press_key(Key::Char('c'), Modifiers::CTRL).unwrap();
    let copied = h.clipboard().expect("the selected part of the summary is copied");
    assert!(!copied.is_empty() && copied.len() < 40, "{copied:?}");
}

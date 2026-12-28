use czkawka_core::common::{make_file_symlink, make_hard_link, path_utils::text_to_path};
use gtk4::{Align, CheckButton, Dialog, Orientation, ResponseType, TextView, TreeIter, TreePath, prelude::*};
use rayon::prelude::*;

use crate::{
    flg,
    gui_structs::{common_tree_view::SubView, gui_data::GuiData},
    help_functions::{add_text_to_text_view, get_full_name_from_path_name, reset_text_view},
    helpers::{
        list_store_operations::clean_invalid_headers,
        model_iter::{iter_list, iter_list_break_with_init},
    },
};

#[derive(PartialEq, Eq, Copy, Clone)]
enum TypeOfTool {
    Hardlinking,
    Symlinking,
}

#[derive(Debug)]
struct SymHardlinkData {
    original_data: String,
    files_to_symhardlink: Vec<String>,
}

pub(crate) fn connect_button_hardlink_symlink(gui_data: &GuiData) {
    // Hardlinking
    {
        let buttons_hardlink = gui_data.bottom_buttons.buttons_hardlink.clone();

        let gui_data = gui_data.clone();

        buttons_hardlink.connect_clicked(move |_| {
            glib::MainContext::default().spawn_local(sym_hard_link_things(gui_data.clone(), TypeOfTool::Hardlinking));
        });
    }

    // Symlinking
    {
        let buttons_symlink = gui_data.bottom_buttons.buttons_symlink.clone();

        let gui_data = gui_data.clone();

        buttons_symlink.connect_clicked(move |_| {
            glib::MainContext::default().spawn_local(sym_hard_link_things(gui_data.clone(), TypeOfTool::Symlinking));
        });
    }
}

async fn sym_hard_link_things(gui_data: GuiData, hardlinking: TypeOfTool) {
    let text_view_errors = gui_data.text_view_errors.clone();
    let window_main = gui_data.window_main.clone();

    let common_tree_views = &gui_data.main_notebook.common_tree_views.clone();
    let sv = common_tree_views.get_current_subview();

    let check_button_settings_confirm_link = gui_data.settings.check_button_settings_confirm_link.clone();

    if !check_if_anything_is_selected_async(sv) {
        return;
    }

    if !check_if_can_link_files(&check_button_settings_confirm_link, &window_main).await {
        return;
    }

    if !check_if_changing_one_item_in_group_and_continue(sv, &window_main).await {
        return;
    }

    hardlink_symlink(sv, hardlinking, &text_view_errors);

    common_tree_views.hide_preview();
}

fn hardlink_symlink(sv: &SubView, hardlinking: TypeOfTool, text_view_errors: &TextView) {
    reset_text_view(text_view_errors);

    let column_header = sv
        .nb_object
        .column_header
        .expect("Linking can be only used for tree views with grouped results");
    let model = sv.get_model();

    let mut vec_tree_path_to_remove: Vec<TreePath> = Vec::new(); // List of hardlinked files without its root
    let mut vec_symhardlink_data: Vec<SymHardlinkData> = Vec::new();

    let mut current_iter: TreeIter = match model.iter_first() {
        Some(t) => t,
        None => return, // No records
    };

    let mut selected_rows = Vec::new();
    iter_list(&model, |m, i| {
        if m.get::<bool>(i, sv.nb_object.column_selection) {
            assert!(
                !m.get::<bool>(i, column_header),
                "Header row shouldn't be selected, please report bug."
            );
            selected_rows.push(m.path(i));
        }
    });

    if selected_rows.is_empty() {
        return; // No selected rows
    }

    let mut current_symhardlink_data: Option<SymHardlinkData> = None;
    let mut current_selected_index = 0;
    loop {
        if model.get::<bool>(&current_iter, column_header) {
            if let Some(current_symhardlink_data) = current_symhardlink_data
                && !current_symhardlink_data.files_to_symhardlink.is_empty()
            {
                vec_symhardlink_data.push(current_symhardlink_data);
            }

            current_symhardlink_data = None;
            assert!(model.iter_next(&mut current_iter), "HEADER, shouldn't be a last item.");
            continue;
        }

        if model.path(&current_iter) == selected_rows[current_selected_index] {
            let file_name = model.get::<String>(&current_iter, sv.nb_object.column_name);
            let path = model.get::<String>(&current_iter, sv.nb_object.column_path);
            let full_file_path = get_full_name_from_path_name(&path, &file_name);

            if let Some(mut current_data) = current_symhardlink_data {
                vec_tree_path_to_remove.push(model.path(&current_iter));
                current_data.files_to_symhardlink.push(full_file_path);
                current_symhardlink_data = Some(current_data);
            } else {
                current_symhardlink_data = Some(SymHardlinkData {
                    original_data: full_file_path,
                    files_to_symhardlink: Vec::new(),
                });
            }

            if current_selected_index == selected_rows.len() - 1 {
                if let Some(current_symhardlink_data) = current_symhardlink_data
                    && !current_symhardlink_data.files_to_symhardlink.is_empty()
                {
                    vec_symhardlink_data.push(current_symhardlink_data);
                }
                break; // There is no more selected items, so we just end checking
            }
            current_selected_index += 1;
        }

        if !model.iter_next(&mut current_iter) {
            if let Some(current_symhardlink_data) = current_symhardlink_data
                && !current_symhardlink_data.files_to_symhardlink.is_empty()
            {
                vec_symhardlink_data.push(current_symhardlink_data);
            }

            break;
        }
    }

    let errors = vec_symhardlink_data
        .into_par_iter()
        .flat_map(|symhardlink_data| {
            let mut err = Vec::new();
            for file_to_be_replaced in symhardlink_data.files_to_symhardlink {
                if hardlinking == TypeOfTool::Symlinking {
                    if let Err(e) = make_file_symlink(
                        text_to_path(&symhardlink_data.original_data),
                        text_to_path(&file_to_be_replaced),
                    ) {
                        err.push(flg!(
                            "symlink_failed",
                            name = symhardlink_data.original_data.clone(),
                            target = file_to_be_replaced,
                            reason = e.to_string()
                        ));
                    }
                } else {
                    if let Err(e) = make_hard_link(
                        text_to_path(&symhardlink_data.original_data),
                        text_to_path(&file_to_be_replaced),
                    ) {
                        err.push(flg!(
                            "hardlink_failed",
                            name = symhardlink_data.original_data.clone(),
                            target = file_to_be_replaced,
                            reason = e.to_string()
                        ));
                    }
                }
            }
            err
        })
        .collect::<Vec<_>>();

    for error in errors {
        add_text_to_text_view(text_view_errors, &error);
    }

    for tree_path in vec_tree_path_to_remove.iter().rev() {
        model.remove(&model.iter(tree_path).expect("Using invalid tree_path"));
    }

    clean_invalid_headers(&model, column_header, sv.nb_object.column_path);
}

fn create_dialog_non_group(window_main: &gtk4::Window) -> Dialog {
    let dialog = Dialog::builder()
        .title(flg!("hard_sym_invalid_selection_title_dialog"))
        .transient_for(window_main)
        .modal(true)
        .build();
    let button_ok = dialog.add_button(&flg!("general_ok_button"), ResponseType::Ok);
    dialog.add_button(&flg!("general_close_button"), ResponseType::Cancel);

    let label: gtk4::Label = gtk4::Label::new(Some(&flg!("hard_sym_invalid_selection_label_1")));
    let label2: gtk4::Label = gtk4::Label::new(Some(&flg!("hard_sym_invalid_selection_label_2")));
    let label3: gtk4::Label = gtk4::Label::new(Some(&flg!("hard_sym_invalid_selection_label_3")));

    button_ok.grab_focus();

    let parent = button_ok
        .parent()
        .expect("Hack 1")
        .parent()
        .expect("Hack 2")
        .downcast::<gtk4::Box>()
        .expect("Hack 3"); // TODO Hack, but not so ugly as before
    parent.set_orientation(Orientation::Vertical);
    parent.insert_child_after(&label, None::<&gtk4::Widget>);
    parent.insert_child_after(&label2, Some(&label));
    parent.insert_child_after(&label3, Some(&label2));

    dialog.set_visible(true);
    dialog
}

pub async fn check_if_changing_one_item_in_group_and_continue(sv: &SubView, window_main: &gtk4::Window) -> bool {
    let model = sv.get_model();
    let column_header = sv
        .nb_object
        .column_header
        .expect("Column header must exists for linking");

    let mut selected_values_in_group = 0;

    if let Some(mut iter) = model.iter_first() {
        assert!(model.get::<bool>(&iter, column_header)); // First element should be header

        loop {
            if !model.iter_next(&mut iter) {
                break;
            }

            if model.get::<bool>(&iter, column_header) {
                if selected_values_in_group == 1 {
                    break;
                }
                selected_values_in_group = 0;
            } else if model.get::<bool>(&iter, sv.nb_object.column_selection) {
                selected_values_in_group += 1;
            }
        }
    } else {
        return false; // No available records
    }

    if selected_values_in_group == 1 {
        let confirmation_dialog = create_dialog_non_group(window_main);

        let response_type = confirmation_dialog.run_future().await;
        if response_type != ResponseType::Ok {
            confirmation_dialog.set_visible(false);
            confirmation_dialog.close();
            return false;
        }
        confirmation_dialog.set_visible(false);
        confirmation_dialog.close();
    }

    true
}

pub(crate) fn check_if_anything_is_selected_async(sv: &SubView) -> bool {
    let model = sv.get_model();

    let column_header = sv
        .nb_object
        .column_header
        .expect("Column header must exists for linking");

    let mut non_header_selected = false;

    iter_list_break_with_init(
        &model,
        |m, i| {
            assert!(m.get::<bool>(i, column_header)); // First element should be header
        },
        |m, i| {
            if !m.get::<bool>(i, column_header) && m.get::<bool>(i, sv.nb_object.column_selection) {
                non_header_selected = true;
                return false;
            }
            true
        },
    );

    non_header_selected
}

pub async fn check_if_can_link_files(
    check_button_settings_confirm_link: &CheckButton,
    window_main: &gtk4::Window,
) -> bool {
    if check_button_settings_confirm_link.is_active() {
        let (confirmation_dialog_link, check_button) = create_dialog_ask_for_linking(window_main);

        let response_type = confirmation_dialog_link.run_future().await;
        if response_type == ResponseType::Ok {
            if !check_button.is_active() {
                check_button_settings_confirm_link.set_active(false);
            }
            confirmation_dialog_link.set_visible(false);
            confirmation_dialog_link.close();
        } else {
            confirmation_dialog_link.set_visible(false);
            confirmation_dialog_link.close();
            return false;
        }
    }
    true
}

fn create_dialog_ask_for_linking(window_main: &gtk4::Window) -> (Dialog, CheckButton) {
    let dialog = Dialog::builder()
        .title(flg!("hard_sym_link_title_dialog"))
        .transient_for(window_main)
        .modal(true)
        .build();
    let button_ok = dialog.add_button(&flg!("general_ok_button"), ResponseType::Ok);
    dialog.add_button(&flg!("general_close_button"), ResponseType::Cancel);

    let label: gtk4::Label = gtk4::Label::new(Some(&flg!("hard_sym_link_label")));
    let check_button: CheckButton = CheckButton::builder()
        .label(flg!("dialogs_ask_next_time"))
        .active(true)
        .halign(Align::Center)
        .build();

    button_ok.grab_focus();

    let parent = button_ok
        .parent()
        .expect("Hack 1")
        .parent()
        .expect("Hack 2")
        .downcast::<gtk4::Box>()
        .expect("Hack 3"); // TODO Hack, but not so ugly as before
    parent.set_orientation(Orientation::Vertical);
    parent.insert_child_after(&label, None::<&gtk4::Widget>);
    parent.insert_child_after(&check_button, Some(&label));

    dialog.set_visible(true);
    (dialog, check_button)
}

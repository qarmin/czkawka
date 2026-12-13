use std::{collections::BTreeMap, default::Default};

use czkawka_core::{
    common::{
        cache::{
            load_cache_from_file_generalized_by_path, load_cache_from_file_generalized_by_size,
            save_cache_to_file_generalized,
        },
        config_cache_path::get_config_cache_path,
        model::HashType,
    },
    helpers::messages::{MessageLimit, Messages},
    re_exported::{FilterType, HashAlg},
    tools::{
        duplicate::{DuplicateEntry, core::get_duplicate_cache_file},
        similar_images::{GeometricInvariance, core::get_similar_images_cache_file},
        similar_videos::{
            DEFAULT_CROP_DETECT, DEFAULT_SKIP_FORWARD_AMOUNT, DEFAULT_VID_HASH_DURATION, DEFAULT_WINDOW_COUNT,
            core::get_similar_videos_cache_file,
        },
    },
};
use gtk4::{Label, ResponseType, Window, prelude::*};
use log::error;

use crate::{
    flg,
    gtk_traits::DialogTraits,
    gui_structs::gui_data::GuiData,
    saving_loading::{load_configuration, reset_configuration, save_configuration},
};

pub(crate) fn connect_settings(gui_data: &GuiData) {
    // Connect scale
    {
        let label_restart_needed = gui_data.settings.label_restart_needed.clone();
        gui_data
            .settings
            .scale_settings_number_of_threads
            .connect_value_changed(move |_| {
                if label_restart_needed.label().is_empty() {
                    label_restart_needed.set_label(&flg!("settings_label_restart"));
                }
            });
    }
    // Connect button settings
    {
        let button_settings = gui_data.header.button_settings.clone();
        let window_settings = gui_data.settings.window_settings.clone();
        button_settings.connect_clicked(move |_| {
            window_settings.set_visible(true);
        });

        let window_settings = gui_data.settings.window_settings.clone();

        window_settings.connect_close_request(move |window| {
            window.set_visible(false);
            glib::Propagation::Stop
        });
    }

    // Connect save configuration button
    {
        let upper_notebook = gui_data.upper_notebook.clone();
        let settings = gui_data.settings.clone();
        let main_notebook = gui_data.main_notebook.clone();
        let text_view_errors = gui_data.text_view_errors.clone();
        let button_settings_save_configuration = gui_data.settings.button_settings_save_configuration.clone();
        button_settings_save_configuration.connect_clicked(move |_| {
            save_configuration(true, &upper_notebook, &main_notebook, &settings, &text_view_errors);
        });
    }
    // Connect load configuration button
    {
        let upper_notebook = gui_data.upper_notebook.clone();
        let settings = gui_data.settings.clone();
        let main_notebook = gui_data.main_notebook.clone();
        let text_view_errors = gui_data.text_view_errors.clone();
        let button_settings_load_configuration = gui_data.settings.button_settings_load_configuration.clone();
        let scrolled_window_errors = gui_data.scrolled_window_errors.clone();
        button_settings_load_configuration.connect_clicked(move |_| {
            load_configuration(
                true,
                &upper_notebook,
                &main_notebook,
                &settings,
                &text_view_errors,
                &scrolled_window_errors,
                None,
            );
        });
    }
    // Connect reset configuration button
    {
        let upper_notebook = gui_data.upper_notebook.clone();
        let settings = gui_data.settings.clone();
        let main_notebook = gui_data.main_notebook.clone();
        let text_view_errors = gui_data.text_view_errors.clone();
        let button_settings_reset_configuration = gui_data.settings.button_settings_reset_configuration.clone();
        button_settings_reset_configuration.connect_clicked(move |_| {
            reset_configuration(true, &upper_notebook, &main_notebook, &settings, &text_view_errors);
        });
    }
    // Connect button for opening cache
    {
        let button_settings_open_cache_folder = gui_data.settings.button_settings_open_cache_folder.clone();
        button_settings_open_cache_folder.connect_clicked(move |_| {
            if let Some(config_cache_path) = get_config_cache_path() {
                if let Err(e) = open::that(&config_cache_path.cache_folder) {
                    error!(
                        "Failed to open config folder \"{}\", reason {e}",
                        config_cache_path.cache_folder.to_string_lossy()
                    );
                }
            } else {
                error!("Failed to get cache folder path");
            }
        });
    }
    // Connect button for opening settings
    {
        let button_settings_open_settings_folder = gui_data.settings.button_settings_open_settings_folder.clone();
        button_settings_open_settings_folder.connect_clicked(move |_| {
            if let Some(config_cache_path) = get_config_cache_path() {
                if let Err(e) = open::that(&config_cache_path.config_folder) {
                    error!(
                        "Failed to open config folder \"{}\", reason {e}",
                        config_cache_path.config_folder.to_string_lossy()
                    );
                }
            } else {
                error!("Failed to get settings folder path");
            }
        });
    }
    // Connect clear cache methods
    {
        {
            let button_settings_duplicates_clear_cache =
                gui_data.settings.button_settings_duplicates_clear_cache.clone();
            let settings_window = gui_data.settings.window_settings.clone();
            let text_view_errors = gui_data.text_view_errors.clone();
            let entry_settings_cache_file_minimal_size =
                gui_data.settings.entry_settings_cache_file_minimal_size.clone();

            button_settings_duplicates_clear_cache.connect_clicked(move |_| {
                let dialog = create_clear_cache_dialog(&flg!("cache_clear_duplicates_title"), &settings_window);
                dialog.set_visible(true);

                let text_view_errors = text_view_errors.clone();
                let entry_settings_cache_file_minimal_size = entry_settings_cache_file_minimal_size.clone();

                dialog.connect_response(move |dialog, response_type| {
                    if response_type == ResponseType::Ok {
                        let mut messages: Messages = Messages::new();
                        for use_prehash in [true, false] {
                            for type_of_hash in [HashType::Xxh3, HashType::Blake3, HashType::Crc32] {
                                let file_name = get_duplicate_cache_file(type_of_hash, use_prehash);
                                let (mut cache_messages, loaded_items) = load_cache_from_file_generalized_by_size::<
                                    DuplicateEntry,
                                >(
                                    &file_name, true, &Default::default()
                                );

                                if let Some(cache_entries) = loaded_items {
                                    let mut hashmap_to_save: BTreeMap<String, DuplicateEntry> = Default::default();
                                    for (_, vec_file_entry) in cache_entries {
                                        for file_entry in vec_file_entry {
                                            hashmap_to_save
                                                .insert(file_entry.path.to_string_lossy().to_string(), file_entry);
                                        }
                                    }

                                    let minimal_cache_size = entry_settings_cache_file_minimal_size
                                        .text()
                                        .as_str()
                                        .parse::<u64>()
                                        .unwrap_or(2 * 1024 * 1024);

                                    let save_messages = save_cache_to_file_generalized(
                                        &file_name,
                                        &hashmap_to_save,
                                        false,
                                        minimal_cache_size,
                                    );
                                    cache_messages.extend_with_another_messages(save_messages);
                                }
                                messages.extend_with_another_messages(cache_messages);
                            }
                        }

                        messages.messages.push(flg!("cache_properly_cleared"));
                        text_view_errors
                            .buffer()
                            .set_text(messages.create_messages_text(MessageLimit::NoLimit).as_str());
                    }
                    dialog.close();
                });
            });
        }
        {
            let button_settings_similar_images_clear_cache =
                gui_data.settings.button_settings_similar_images_clear_cache.clone();
            let settings_window = gui_data.settings.window_settings.clone();
            let text_view_errors = gui_data.text_view_errors.clone();

            button_settings_similar_images_clear_cache.connect_clicked(move |_| {
                let dialog = create_clear_cache_dialog(&flg!("cache_clear_similar_images_title"), &settings_window);
                dialog.set_visible(true);

                let text_view_errors = text_view_errors.clone();

                dialog.connect_response(move |dialog, response_type| {
                    if response_type == ResponseType::Ok {
                        let mut messages: Messages = Messages::new();
                        for hash_size in [8, 16, 32, 64] {
                            for image_filter in [
                                FilterType::Lanczos3,
                                FilterType::CatmullRom,
                                FilterType::Gaussian,
                                FilterType::Nearest,
                                FilterType::Triangle,
                            ] {
                                for hash_alg in [
                                    HashAlg::Blockhash,
                                    HashAlg::Gradient,
                                    HashAlg::DoubleGradient,
                                    HashAlg::VertGradient,
                                    HashAlg::Mean,
                                    HashAlg::Median,
                                ] {
                                    for geometric_invariance in [
                                        GeometricInvariance::Off,
                                        GeometricInvariance::MirrorFlip,
                                        GeometricInvariance::MirrorFlipRotate90,
                                    ] {
                                        let file_name = get_similar_images_cache_file(
                                            hash_size,
                                            hash_alg,
                                            image_filter,
                                            geometric_invariance,
                                        );
                                        let (mut cache_messages, loaded_items) =
                                            load_cache_from_file_generalized_by_path::<
                                                czkawka_core::tools::similar_images::ImagesEntry,
                                            >(
                                                &file_name, true, &Default::default()
                                            );

                                        if let Some(cache_entries) = loaded_items {
                                            let save_messages =
                                                save_cache_to_file_generalized(&file_name, &cache_entries, false, 0);
                                            cache_messages.extend_with_another_messages(save_messages);
                                        }
                                        messages.extend_with_another_messages(cache_messages);
                                    }
                                }
                            }
                        }

                        messages.messages.push(flg!("cache_properly_cleared"));
                        text_view_errors
                            .buffer()
                            .set_text(messages.create_messages_text(MessageLimit::NoLimit).as_str());
                    }
                    dialog.close();
                });
            });
        }
        {
            let button_settings_similar_videos_clear_cache =
                gui_data.settings.button_settings_similar_videos_clear_cache.clone();
            let settings_window = gui_data.settings.window_settings.clone();
            let text_view_errors = gui_data.text_view_errors.clone();

            button_settings_similar_videos_clear_cache.connect_clicked(move |_| {
                let dialog = create_clear_cache_dialog(&flg!("cache_clear_similar_videos_title"), &settings_window);
                dialog.set_visible(true);

                let text_view_errors = text_view_errors.clone();

                dialog.connect_response(move |dialog, response_type| {
                    if response_type == ResponseType::Ok {
                        let file_name = get_similar_videos_cache_file(
                            DEFAULT_SKIP_FORWARD_AMOUNT,
                            DEFAULT_VID_HASH_DURATION,
                            DEFAULT_CROP_DETECT,
                            DEFAULT_WINDOW_COUNT,
                        );
                        let (mut messages, loaded_items) = load_cache_from_file_generalized_by_path::<
                            czkawka_core::tools::similar_videos::VideosEntry,
                        >(
                            &file_name, true, &Default::default()
                        );

                        if let Some(cache_entries) = loaded_items {
                            let save_messages = save_cache_to_file_generalized(&file_name, &cache_entries, false, 0);
                            messages.extend_with_another_messages(save_messages);
                        }

                        messages.messages.push(flg!("cache_properly_cleared"));
                        text_view_errors
                            .buffer()
                            .set_text(messages.create_messages_text(MessageLimit::NoLimit).as_str());
                    }
                    dialog.close();
                });
            });
        }
    }
}

fn create_clear_cache_dialog(title_str: &str, window_settings: &Window) -> gtk4::Dialog {
    let dialog = gtk4::Dialog::builder()
        .title(title_str)
        .modal(true)
        .transient_for(window_settings)
        .build();
    dialog.add_button(&flg!("general_ok_button"), ResponseType::Ok);
    dialog.add_button(&flg!("general_close_button"), ResponseType::Cancel);

    let label = Label::builder().label(flg!("cache_clear_message_label_1")).build();
    let label2 = Label::builder().label(flg!("cache_clear_message_label_2")).build();
    let label3 = Label::builder().label(flg!("cache_clear_message_label_3")).build();
    let label4 = Label::builder().label(flg!("cache_clear_message_label_4")).build();

    let internal_box = dialog.get_box_child();
    internal_box.append(&label);
    internal_box.append(&label2);
    internal_box.append(&label3);
    internal_box.append(&label4);
    dialog
}

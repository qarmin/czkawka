use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        model::CheckingMethod,
        split_path,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        same_music,
        same_music::{MusicEntry, MusicSimilarity, SameMusic, SameMusicParameters, core::format_audio_duration},
    },
};
use humansize::{BINARY, format_size};
use slint::{SharedString, Weak};

use crate::{
    ActiveTab, MainWindow,
    common::{MAX_INT_DATA_SIMILAR_MUSIC, MAX_STR_DATA_SIMILAR_MUSIC, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, finish_scan, get_dt_timestamp_string, get_text_messages,
        grouped_rows, reset_selection_at_end, rows_into_model, set_common_settings, set_tab_info_text,
    },
    flk,
    settings::model::{ComboBoxItems, SettingsCustom},
};

pub(crate) fn no_tags_selected(settings: &SettingsCustom, combo_box_items: &ComboBoxItems) -> bool {
    combo_box_items.audio_check_type.value == CheckingMethod::AudioTags
        && !(settings.similar_music_sub_title
            || settings.similar_music_sub_artist
            || settings.similar_music_sub_bitrate
            || settings.similar_music_sub_length
            || settings.similar_music_sub_year
            || settings.similar_music_sub_genre)
}

pub(crate) fn scan_similar_music(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let mut music_similarity: MusicSimilarity = MusicSimilarity::NONE;
            if sd.custom_settings.similar_music_sub_title {
                music_similarity |= MusicSimilarity::TRACK_TITLE;
            }
            if sd.custom_settings.similar_music_sub_artist {
                music_similarity |= MusicSimilarity::TRACK_ARTIST;
            }
            if sd.custom_settings.similar_music_sub_bitrate {
                music_similarity |= MusicSimilarity::BITRATE;
            }
            if sd.custom_settings.similar_music_sub_length {
                music_similarity |= MusicSimilarity::LENGTH;
            }
            if sd.custom_settings.similar_music_sub_year {
                music_similarity |= MusicSimilarity::YEAR;
            }
            if sd.custom_settings.similar_music_sub_genre {
                music_similarity |= MusicSimilarity::GENRE;
            }

            let params = SameMusicParameters::new(
                music_similarity,
                sd.custom_settings.similar_music_sub_approximate_comparison,
                sd.combo_box_items.audio_check_type.value,
                sd.custom_settings.similar_music_sub_minimal_fragment_duration_value,
                sd.custom_settings.similar_music_sub_maximum_difference_value as f64,
                sd.custom_settings
                    .similar_music_compare_fingerprints_only_with_similar_titles,
            );
            let mut tool = SameMusic::new(params);
            set_common_settings(&mut tool, &sd.custom_settings);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);

            let mut vector: Vec<_> = if tool.get_use_reference() {
                tool.get_similar_music_referenced()
                    .iter()
                    .cloned()
                    .map(|(original, others)| (Some(original), others))
                    .collect()
            } else {
                tool.get_duplicated_music_entries()
                    .iter()
                    .cloned()
                    .map(|items| (None, items))
                    .collect()
            };

            vector.sort_by_cached_key(|(_, a)| u64::MAX - a.iter().map(|e| e.size).sum::<u64>());
            for (_first_entry, vec_fe) in &mut vector {
                vec_fe.sort_unstable_by_key(|a| u64::MAX - a.size);
            }

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let items_found = info.number_of_duplicates;
            let groups = info.number_of_groups;
            sd.shared_models.lock().expect("Mutex poisoned").shared_same_music_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = grouped_rows(vector, prepare_data_model_similar_music);
            a.upgrade_in_event_loop(move |app| {
                write_similar_music_results(&app, rows, messages_data, info, sd, stopped_search, items_found, groups);
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_similar_music_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: same_music::Info,
    sd: ScanData,
    stopped_search: bool,
    items_found: usize,
    groups: usize,
) {
    let scanning_time_str = crate::screenshots::scan_time(info.scanning_time);

    app.set_similar_music_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        finish_scan(app, ActiveTab::SimilarMusic, critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_similar_music_files",
            items_found = items_found,
            groups = groups,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Similar Music", &result_message);
        }
        finish_scan(app, ActiveTab::SimilarMusic, result_message.into());
    }
    set_tab_info_text(app, ActiveTab::SimilarMusic, messages_data.messages);
    reset_selection_at_end(app, ActiveTab::SimilarMusic);
}
fn prepare_data_model_similar_music(fe: MusicEntry) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let data_model_str_arr: [SharedString; MAX_STR_DATA_SIMILAR_MUSIC] = [
        format_size(fe.size, BINARY).into(),
        file.into(),
        fe.track_title.clone().into(),
        fe.track_artist.clone().into(),
        fe.year.clone().into(),
        fe.bitrate.to_string().into(),
        format_audio_duration(fe.length).into(),
        fe.genre.clone().into(),
        directory.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_SIMILAR_MUSIC] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        fe.bitrate as i32,
        fe.length as i32,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}

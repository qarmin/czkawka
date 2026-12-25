use crate::{ChangedRows, settings::model::SettingsCustom};

/// Which settings shown in the settings window differ from the saved preset
pub(crate) fn changed_rows(saved: &SettingsCustom, now: &SettingsCustom) -> ChangedRows {
    ChangedRows {
        folders: false,
        excluded_items: false,
        allowed_extensions: false,
        excluded_extensions: false,
        file_size: false,
        tool_scopes: saved.tool_scopes != now.tool_scopes,
        recursive_search: saved.recursive_search != now.recursive_search,
        ignore_other_filesystems: saved.ignore_other_file_systems != now.ignore_other_file_systems,
        hide_hard_links: saved.hide_hard_links != now.hide_hard_links,
        thread_number: saved.thread_number != now.thread_number,
        duplicate_image_preview: saved.duplicate_image_preview != now.duplicate_image_preview,
        duplicate_hash_cache_size: saved.duplicate_minimal_hash_cache_size != now.duplicate_minimal_hash_cache_size,
        duplicate_use_prehash: saved.duplicate_use_prehash != now.duplicate_use_prehash,
        duplicate_prehash_cache_size: saved.duplicate_minimal_prehash_cache_size
            != now.duplicate_minimal_prehash_cache_size,
        similar_images_preview: saved.similar_images_show_image_preview != now.similar_images_show_image_preview,
        similar_videos_preview: saved.video_thumbnails_preview != now.video_thumbnails_preview,
        clear_unused_thumbnails: saved.clear_unused_video_thumbnails != now.clear_unused_video_thumbnails,
        use_cache: saved.use_cache != now.use_cache,
        save_as_json: saved.save_also_as_json != now.save_also_as_json,
        delete_outdated_cache: saved.delete_outdated_cache_entries != now.delete_outdated_cache_entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_settings_have_no_changed_rows() {
        let saved = SettingsCustom::default();
        let rows = changed_rows(&saved, &saved.clone());
        assert!(!rows.folders && !rows.recursive_search && !rows.tool_scopes && !rows.use_cache);
    }

    #[test]
    fn only_the_edited_rows_are_marked() {
        let saved = SettingsCustom::default();
        let mut now = saved.clone();
        now.recursive_search = !saved.recursive_search;
        now.use_cache = !saved.use_cache;
        let rows = changed_rows(&saved, &now);
        assert!(rows.recursive_search);
        assert!(rows.use_cache);
        assert!(!rows.excluded_items);
        assert!(!rows.hide_hard_links);
    }
}

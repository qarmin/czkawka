//! The keys of the nodes: constants shared by the views and the tests, prefixed by the screen because a key is global in
//! the window.

use crate::{Choice, FilterField, PathList, Setting, data::Tool};

pub const NAV: &str = "nav";
pub const NAV_TOOL: &str = "nav-tool";
pub const BACK_SHORTCUT: &str = "back-shortcut";
pub const NAV_TOOLS: &str = "nav-tools";
pub const NAV_DIRECTORIES: &str = "nav-directories";
pub const NAV_SETTINGS: &str = "nav-settings";

pub const HOME: &str = "home";
pub const HOME_LIST: &str = "home-list";
pub const HOME_INTRO: &str = "home-intro";

pub const DIRECTORIES: &str = "directories";
pub const DIRECTORIES_BODY: &str = "directories-body";
pub const PATH_INPUT: &str = "directories-input";
pub const FILES_ACCESS: &str = "directories-files-access";
pub const FILES_ACCESS_GRANT: &str = "directories-files-access-grant";
pub const NO_ACCESS_GRANT: &str = "tool-no-access-grant";
pub const ADD_ROW: &str = "directories-add";
pub const ADD_INCLUDED: &str = "directories-add-included";
pub const ADD_EXCLUDED: &str = "directories-add-excluded";

pub const SETTINGS: &str = "settings";
pub const SETTINGS_LIST: &str = "settings-list";
pub const SETTINGS_TABS: &str = "settings-tabs";
pub const SETTINGS_SCAN: &str = "settings-scan";
pub const SETTINGS_TOOLS: &str = "settings-tools";
pub const SETTINGS_FILTERS: &str = "settings-filters";
pub const SETTINGS_MIN_SIZE: &str = "settings-min-size";
pub const SETTINGS_MAX_SIZE: &str = "settings-max-size";
pub const SETTINGS_INFO: &str = "settings-info";

pub const DELETE_DIALOG: &str = "delete-dialog";
pub const DELETE_QUESTION: &str = "delete-question";
pub const DELETE_WARNING: &str = "delete-warning";
pub const DELETE_BUTTONS: &str = "delete-buttons";
pub const DELETE_CANCEL: &str = "delete-cancel";
pub const DELETE_CONFIRM: &str = "delete-confirm";
pub const DISK_DELETE_DIALOG: &str = "disk-delete-dialog";
pub const DISK_DELETE_QUESTION: &str = "disk-delete-question";
pub const DISK_DELETE_CANCEL: &str = "disk-delete-cancel";
pub const DISK_DELETE_CONFIRM: &str = "disk-delete-confirm";
pub const BATCH_DIALOG: &str = "batch-dialog";
pub const BATCH_TITLE: &str = "batch-title";
pub const BATCH_COUNT: &str = "batch-count";
pub const STOPPING_DIALOG: &str = "stopping-dialog";
pub const STOPPING_TITLE: &str = "stopping-title";
pub const STOPPING_BODY: &str = "stopping-body";
pub const BATCH_STOP: &str = "batch-stop";
pub const FAILURES_DIALOG: &str = "failures-dialog";
pub const FAILURES_TEXT: &str = "failures-text";
pub const PERMISSION_DIALOG: &str = "permission-dialog";
pub const PERMISSION_DIALOG_TITLE: &str = "permission-title";
pub const PERMISSION_TEXT: &str = "permission-text";
pub const PERMISSION_CANCEL: &str = "permission-cancel";
pub const PERMISSION_GRANT: &str = "permission-grant";
pub const FAILURES_OK: &str = "failures-ok";
pub const FIX_DIALOG: &str = "fix-dialog";
pub const FIX_QUESTION: &str = "fix-question";
pub const FIX_BUTTONS: &str = "fix-buttons";
pub const FIX_CANCEL: &str = "fix-cancel";
pub const FIX_CONFIRM: &str = "fix-confirm";

pub fn tool_card(tool: Tool) -> String {
    format!("home-card-{}", tool.slug())
}

pub fn tool_page(tool: Tool) -> String {
    format!("tool-{}", tool.slug())
}

pub fn selected_count(tool: Tool) -> String {
    format!("selected-count-{}", tool.slug())
}

pub fn actions_spacer(tool: Tool) -> String {
    format!("actions-spacer-{}", tool.slug())
}

pub fn actions(tool: Tool) -> String {
    format!("tool-{}-actions", tool.slug())
}

pub fn back(tool: Tool) -> String {
    format!("tool-{}-back", tool.slug())
}

pub fn scan(tool: Tool) -> String {
    format!("tool-{}-scan", tool.slug())
}

pub fn stop(tool: Tool) -> String {
    format!("tool-{}-stop", tool.slug())
}

pub fn select(tool: Tool) -> String {
    format!("tool-{}-select", tool.slug())
}

pub fn select_mode(tool: Tool, mode: crate::selection::SelectMode) -> String {
    format!("tool-{}-select-{}", tool.slug(), mode.slug())
}

pub fn deselect_mode(tool: Tool, mode: crate::selection::DeselectMode) -> String {
    format!("tool-{}-deselect-{}", tool.slug(), mode.slug())
}

pub const SELECTION_CLOSE: &str = "selection-close";
pub const SELECTION_SHEET: &str = "selection-sheet";
pub const EDIT_SHEET: &str = "edit-sheet";
pub const EDIT_PASTE: &str = "edit-paste";
pub const DESELECTION_SHEET: &str = "deselection-sheet";

pub fn clear(tool: Tool) -> String {
    format!("tool-{}-clear", tool.slug())
}

pub fn delete(tool: Tool) -> String {
    format!("tool-{}-delete", tool.slug())
}

pub fn fix(tool: Tool) -> String {
    format!("tool-{}-fix", tool.slug())
}

pub fn progress(tool: Tool) -> String {
    format!("tool-{}-progress", tool.slug())
}

pub fn summary(tool: Tool) -> String {
    format!("tool-{}-summary", tool.slug())
}

pub fn breadcrumb(level: usize) -> String {
    format!("disk-usage-breadcrumb-{level}")
}

pub const SEARCH_TEXT: &str = "file-search-text";
pub const SEARCH_OPTIONS: &str = "file-search-options";

pub fn search_sort(sort: crate::SearchSort) -> String {
    format!("file-search-sort-{}", sort.slug())
}

pub fn search_option(option: crate::SearchOption) -> String {
    format!("file-search-option-{}", option.slug())
}

pub fn search_category(index: usize) -> String {
    format!("file-search-category-{index}")
}

pub const SETTINGS_LANGUAGE: &str = "settings-language";
pub const LANGUAGE: &str = "settings-language-button";
pub const LANGUAGE_SHEET: &str = "language-sheet";
pub const LANGUAGE_LIST: &str = "language-list";
pub const LANGUAGE_CLOSE: &str = "language-close";

pub fn language(index: usize) -> String {
    format!("language-{index}")
}

pub fn path_reference(index: usize) -> String {
    format!("directories-included-reference-{index}")
}

pub const MENU_PREVIEW: &str = "menu-preview";

pub const NOTIFICATIONS_BANNER: &str = "settings-notifications-banner";
pub const BROKEN_FILES_NOTE: &str = "settings-broken-files-note";
pub const FINGERPRINT_WARNING: &str = "settings-fingerprint-warning";
pub const NOTIFICATIONS_ENABLE: &str = "settings-notifications-enable";

pub fn link(link: crate::Link) -> String {
    format!("info-link-{}", link.slug())
}

pub const INFO_LINKS: &str = "info-links";
pub const INFO_CACHE: &str = "info-cache";
pub const INFO_CACHE_BUTTONS: &str = "info-cache-buttons";
pub const CACHE_SIZE: &str = "info-cache-size";
pub const INFO_LOGS: &str = "info-logs";
pub const LOGS_EXPORT: &str = "info-logs-export";
pub const CACHE_CLEAR: &str = "info-cache-clear";
pub const THUMBNAILS_CLEAR: &str = "info-thumbnails-clear";
pub const INFO_LOGO: &str = "info-logo";
pub const INFO_LOGO_ROW: &str = "info-logo-row";
pub const INFO_NAME_ROW: &str = "info-name-row";
pub const INFO_NAME: &str = "info-name";
pub const INFO_ABOUT: &str = "info-about";
pub const INFO_LICENSE: &str = "info-license";
pub const INFO_ABOUT_LABEL: &str = "info-about-label";
pub const INFO_DIAGNOSTICS: &str = "info-diagnostics";
pub const INFO_PERMISSION: &str = "info-permission";
pub const INFO_PERMISSION_GRANT: &str = "info-permission-grant";

pub const TEMPORARY_RESET: &str = "settings-temporary-reset";

pub const GALLERY_TOGGLE: &str = "gallery-toggle";

pub fn gallery_tile(tool: Tool, index: usize) -> String {
    format!("gallery-{}-{index}-tile", tool.slug())
}

pub const BREADCRUMB: &str = "disk-usage-breadcrumb";

pub fn results(tool: Tool) -> String {
    format!("tool-{}-results", tool.slug())
}

/// Never contains `-row-`, which a child key of a `virtual_list` must not have.
pub fn result_row(tool: Tool, index: usize) -> String {
    format!("tool-{}-item-{index}", tool.slug())
}

pub fn list(which: PathList) -> String {
    format!("directories-{}", which.slug())
}

pub fn list_title(which: PathList) -> String {
    format!("directories-{}-title", which.slug())
}

pub fn list_empty(which: PathList) -> String {
    format!("directories-{}-empty", which.slug())
}

pub fn path_row(which: PathList, index: usize) -> String {
    format!("directories-{}-path-{index}", which.slug())
}

pub fn setting(setting: Setting) -> String {
    format!("settings-{}", setting.slug())
}

pub const BROWSE_ROW: &str = "directories-browse";
pub const BROWSE_INCLUDED: &str = "directories-browse-included";
pub const BROWSE_EXCLUDED: &str = "directories-browse-excluded";
pub const NOTICE: &str = "directories-notice";
pub const INFO_NOTICE: &str = "info-notice";
pub const VOLUMES: &str = "directories-volumes";
pub const VOLUMES_TITLE: &str = "directories-volumes-title";

pub fn volume(index: usize) -> String {
    format!("directories-volume-{index}")
}

pub fn volume_toggle(which: PathList, index: usize) -> String {
    format!("directories-volume-{index}-{}", which.slug())
}

pub fn path_open(which: PathList, index: usize) -> String {
    format!("{}-open", path_row(which, index))
}

pub fn path_remove(which: PathList, index: usize) -> String {
    format!("{}-remove", path_row(which, index))
}

pub const SETTINGS_COMMON: &str = "settings-common";
pub const SETTINGS_DISK_USAGE: &str = "settings-disk-usage";
pub const SETTINGS_NOTIFICATIONS: &str = "settings-notifications";
pub const SETTINGS_APPEARANCE: &str = "settings-appearance";

pub fn filter(field: FilterField) -> String {
    format!("settings-filter-{}", field.slug())
}

pub fn choice(choice: Choice) -> String {
    format!("settings-choice-{}", choice.slug())
}

pub fn settings_group(tool: Tool) -> String {
    format!("settings-group-{}", tool.slug())
}

pub const MENU_SHEET: &str = "row-menu";
pub const MENU_PATH: &str = "row-menu-path";
pub const MENU_TITLE: &str = "row-menu-title";
pub const MENU_ERROR: &str = "row-menu-error";
pub const MENU_OPEN_FILE: &str = "row-menu-open-file";
pub const MENU_OPEN_FOLDER: &str = "row-menu-open-folder";
pub const MENU_DELETE: &str = "row-menu-delete";
pub const MENU_SHARE: &str = "row-menu-share";
pub const MENU_RENAME_INPUT: &str = "row-menu-rename-input";
pub const MENU_RENAME: &str = "row-menu-rename";
pub const MENU_CLOSE: &str = "row-menu-close";

pub fn result_menu(tool: Tool, index: usize) -> String {
    format!("{}-menu", result_row(tool, index))
}

pub fn result_open(tool: Tool, index: usize) -> String {
    format!("{}-open", result_row(tool, index))
}

pub const COMPARE_SHEET: &str = "compare";
pub const COMPARE_CLOSE: &str = "compare-close";
pub const COMPARE_SWAP: &str = "compare-swap";
pub const COMPARE_INFO: &str = "compare-info";
pub const COMPARE_INFO_PANEL: &str = "compare-info-panel";
pub const COMPARE_PREV_GROUP: &str = "compare-group-prev";
pub const COMPARE_NEXT_GROUP: &str = "compare-group-next";
pub const COMPARE_SLIDER: &str = "compare-slider";
pub const COMPARE_STAGE: &str = "compare-stage";

pub fn compare_mode(mode: crate::compare::Mode) -> String {
    format!("compare-mode-{}", mode.slug())
}

pub fn compare(tool: Tool) -> String {
    format!("compare-{}", tool.slug())
}

pub fn compare_picture(side: crate::compare::Side) -> String {
    format!("compare-picture-{}", side.slug())
}

pub fn compare_set(side: crate::compare::Side, position: usize) -> String {
    format!("compare-{}-{position}", side.slug())
}

pub const ACCESS_HEADER: &str = "info-access";
pub const ACCESS_RUN: &str = "info-access-run";
pub const ACCESS_STOP: &str = "info-access-stop";
pub const ACCESS_DIALOG: &str = "access-dialog";
pub const ACCESS_OK: &str = "access-ok";
pub const CLEAR_DIALOG: &str = "clear-dialog";
pub const CLEAR_QUESTION: &str = "clear-question";
pub const CLEAR_CANCEL: &str = "clear-cancel";
pub const CLEAR_CONFIRM: &str = "clear-confirm";
pub const LOGS_DIALOG: &str = "logs-dialog";
pub const LOGS_DIALOG_TEXT: &str = "logs-dialog-text";
pub const LOGS_DIALOG_PATH: &str = "logs-dialog-path";
pub const LOGS_OPEN_FOLDER: &str = "logs-open-folder";
pub const LOGS_OK: &str = "logs-ok";
pub const ACCESS_RESULT: &str = "info-access-result";
pub const ACCESS_BOX: &str = "info-access-box";
pub const ACCESS_BUTTONS: &str = "info-access-buttons";

pub const DIR_CHECK_OPEN: &str = "directories-check-open";
pub const DIR_CHECK_DIALOG: &str = "dir-check-dialog";
pub const DIR_CHECK_RUN: &str = "dir-check-run";
pub const DIR_CHECK_CLOSE: &str = "dir-check-close";
pub const DIR_CHECK_STATUS: &str = "dir-check-status";
pub const DIR_CHECK_WARNING: &str = "dir-check-warning";
pub const DIR_CHECK_BUTTONS: &str = "dir-check-buttons";

pub fn dir_check_stat(name: &str) -> String {
    format!("dir-check-{name}")
}

pub const DIRS_BAR: &str = "directories-bar";
pub const DIRS_VOLUMES_BUTTON: &str = "directories-volumes-button";
pub const DIRS_CUSTOM_BUTTON: &str = "directories-custom-button";
pub const DIRS_POPUP: &str = "directories-popup";
pub const DIRS_POPUP_CLOSE: &str = "directories-popup-close";
pub const PATH_EDIT: &str = "directories-path-edit";
pub const PATH_EDIT_CANCEL: &str = "directories-path-edit-cancel";
pub const PATH_EDIT_ADD: &str = "directories-path-edit-add";

pub fn custom_pick(which: PathList, index: usize) -> String {
    format!("directories-custom-{index}-pick-{}", which.slug())
}

pub fn custom_edit(which: PathList, index: usize) -> String {
    format!("directories-custom-{index}-edit-{}", which.slug())
}

pub const LICENSES_POPUP: &str = "licenses-popup";
pub const LICENSES_CLOSE: &str = "licenses-close";
pub const LICENSES_OPEN: &str = "licenses-open";
pub const LICENSES_TEXT: &str = "licenses-text";

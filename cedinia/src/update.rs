//! The state transitions: one function that applies a message to the application.

use std::time::{Duration, Instant};

use super::{
    Arc, AtomicBool, Cedinia, MAX_SIZES, MIN_SIZES, Msg, Ordering, Outcome, Phase, Screen, Setting, SettingsTab,
    Source, Task, Tool, cache, edit_menu::EditAction, enable_notifications, i18n, logs, look, open,
    request_files_access, scan,
};

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(100);
const TAP_MAX: Duration = Duration::from_millis(500);

impl Cedinia {
    fn file_search_mut(&mut self) -> Option<&mut crate::search::FileSearchData> {
        self.scans.get_mut(&Tool::FileSearch)?.search.as_mut()
    }

    /// Filters and sorts the table on a worker after `delay`, unless a newer change comes first.
    fn search_task(&mut self, delay: Duration) -> Task<Msg> {
        let Some(search) = self.file_search_mut() else {
            return Task::none();
        };
        let job = search.job(delay);
        Task::run(move || Msg::SearchDone(job.run().map(Box::new)))
    }

    pub(crate) fn apply(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Show(screen) => {
                if screen == self.screen {
                    return Task::none();
                }
                self.screen = screen;
                self.dirs_popup = None;
                self.path_edit = None;
                self.close_dir_check();
                self.files_access = self.query_files_access();
                self.notifications_enabled = self.query_notifications();
                if screen == Screen::Directories {
                    self.refresh_volumes();
                }
                if screen == Screen::Settings {
                    self.settings_tab = SettingsTab::General;
                    if self.source == Source::Real {
                        return Task::run(cache::measure);
                    }
                }
            }
            Msg::RequestFilesAccess => request_files_access(),
            Msg::EnableNotifications => enable_notifications(),
            Msg::OpenUrl(link) => {
                if let Err(error) = open::open_url(link.url()) {
                    self.notice = Some(error);
                }
            }
            Msg::RefreshCache => return Task::run(cache::measure),
            Msg::OpenCacheFolder => match cache::folder() {
                Some(folder) => {
                    if let Err(error) = open::open_directory(&folder) {
                        self.notice = Some(error);
                    }
                }
                None => self.notice = Some("The application has no cache folder".to_owned()),
            },
            Msg::ExportLogs => {
                if self.log_exporting {
                    return Task::none();
                }
                self.log_exporting = true;
                return Task::run(|| Msg::LogsExported(logs::export().map_err(|error| error.to_string())));
            }
            Msg::LogsExported(result) => {
                self.log_exporting = false;
                self.log_export = Some(result);
            }
            Msg::DismissLogExport => self.log_export = None,
            Msg::OpenLogFolder => {
                if let Some(Ok(folder)) = &self.log_export
                    && let Err(error) = open::open_directory(folder)
                {
                    self.notice = Some(error);
                }
            }
            Msg::DismissAccessResult => self.access_test = crate::access::AccessTest::Idle,
            Msg::AskClear(what) => self.confirm_clear = Some(what),
            Msg::DismissPermission => self.permission_popup = false,
            Msg::GrantPermission => {
                self.permission_popup = false;
                request_files_access();
            }
            Msg::CancelClear => self.confirm_clear = None,
            Msg::RunAccessTest => return self.start_access_test(),
            Msg::StopAccessTest => self.stop_access_test(),
            Msg::AccessTestDone(report) => self.finish_access_test(report),
            Msg::OpenDirCheck => self.dir_check = Some(Default::default()),
            Msg::RunDirCheck => return self.start_dir_check(),
            Msg::CloseDirCheck => self.close_dir_check(),
            Msg::StopDirCheck => self.stop_dir_check(),
            Msg::DirCheckProgress(count) => self.progress_dir_check(count),
            Msg::DirCheckDone(stats) => self.finish_dir_check(stats),
            Msg::CacheSize { thumbnails, app } => {
                self.thumbnail_bytes = Some(thumbnails);
                self.cache_bytes = Some(app);
            }
            Msg::ClearCache => {
                self.confirm_clear = None;
                if let Err(error) = cache::clear() {
                    self.notice = Some(error.to_string());
                }
                return Task::run(cache::measure);
            }
            Msg::ClearThumbnails => {
                self.confirm_clear = None;
                self.previews.clear();
                crate::thumb_cache::clear();
                return Task::run(cache::measure);
            }
            Msg::Open(tool) => {
                self.last_tool = Some(tool);
                self.screen = Screen::Tool(tool);
            }
            Msg::StartScan(tool) => return self.start_scan(tool),
            Msg::StopScan(tool) => {
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.stop.store(true, Ordering::Relaxed);
                    state.stopping = true;
                }
            }
            Msg::Progress(tool, id, stage) => {
                if let Some(state) = self
                    .scans
                    .get_mut(&tool)
                    .filter(|state| state.phase == Phase::Scanning(id))
                {
                    state.stage = stage;
                }
            }
            Msg::Finished(tool, id, output) => {
                let cover = self.prefs.gallery_cover;
                let announce = output.found.filter(|_| !output.stopped);
                if let Some(state) = self
                    .scans
                    .get_mut(&tool)
                    .filter(|state| state.phase == Phase::Scanning(id))
                {
                    state.phase = Phase::Done;
                    state.set_rows(output.rows);
                    state.summary = output.summary;
                    state.stopped = output.stopped;
                    state.disk = output.disk;
                    state.search = output.search;
                    state.clear_thumbnails(cover);
                    state.visible_rows.clear();
                    state.show_directory();
                    state.stop = Arc::new(AtomicBool::new(false));
                    let notice = announce.map_or_else(Task::none, |found| self.finished_notice(found));
                    return notice;
                }
            }
            Msg::DiskEnter(index) => {
                if let Some(state) = self.scans.get_mut(&Tool::DiskUsage)
                    && state.disk.as_mut().is_some_and(|disk| disk.enter(index))
                {
                    state.show_directory();
                }
            }
            Msg::DiskUp(level) => {
                if let Some(state) = self.scans.get_mut(&Tool::DiskUsage) {
                    if let Some(disk) = &mut state.disk {
                        disk.go_up_to(level);
                    }
                    state.show_directory();
                }
            }
            Msg::Thumbnail(tool, path, source) => {
                let cover = self.prefs.gallery_cover;
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.store_thumbnail(path, source, cover);
                }
            }
            Msg::Visible(tool, rows) => return self.load_visible(tool, rows.collect()),
            Msg::GalleryVisible(tool, groups) => {
                let rows = self.scans.get(&tool).map_or_else(Vec::new, |state| {
                    let all = crate::compare::groups(state);
                    all.get(groups)
                        .into_iter()
                        .flatten()
                        .flat_map(|(_, files)| files.iter().copied())
                        .collect()
                });
                return self.load_visible(tool, rows);
            }
            Msg::ThumbnailsDone => {}
            Msg::SearchText(text) => {
                if let Some(search) = self.file_search_mut() {
                    search.text = text;
                }
                return self.search_task(SEARCH_DEBOUNCE);
            }
            Msg::SearchOptionsOpen(open) => {
                if let Some(search) = self
                    .scans
                    .get_mut(&Tool::FileSearch)
                    .and_then(|state| state.search.as_mut())
                {
                    search.options_open = open;
                }
            }
            Msg::SearchOption(option) => {
                if let Some(search) = self.file_search_mut() {
                    search.toggle(option);
                }
                return self.search_task(Duration::ZERO);
            }
            Msg::SearchCategory(category) => {
                if let Some(search) = self.file_search_mut() {
                    search.toggle_category(category);
                }
                return self.search_task(Duration::ZERO);
            }
            Msg::SearchSort(sort) => {
                if let Some(search) = self.file_search_mut() {
                    search.sort_by(sort);
                }
                return self.search_task(Duration::ZERO);
            }
            Msg::ToggleRow(tool, index) => {
                if let Some(state) = self.scans.get_mut(&tool)
                    && let Some(row) = state.rows.get(index).filter(|row| row.selectable())
                    && !state.checked.remove(&row.path)
                {
                    state.checked.insert(row.path.clone());
                }
            }
            Msg::SearchDone(result) => {
                if let Some(state) = self.scans.get_mut(&Tool::FileSearch)
                    && let Some(search) = &mut state.search
                    && let Some(rows) = result.and_then(|result| search.apply(*result))
                {
                    state.set_rows(rows);
                }
            }
            Msg::OpenMenu(tool, index) => {
                self.notice = None;
                self.rename_input = self.file_name_of(tool, index);
                self.menu = Some((tool, index));
            }
            Msg::Preview(path, preview) => {
                if let Some(preview) = preview {
                    self.previews.insert(path, preview);
                }
            }
            Msg::CloseMenu => self.menu = None,
            Msg::OpenFile(tool, index) => self.open_row(tool, index, open::open_file),
            Msg::OpenFolder(tool, index) => self.open_row(tool, index, open::open_folder),
            Msg::ShareFile(tool, index) => return self.share_row(tool, index),
            Msg::ShareDone(result) => {
                if let Err(error) = result {
                    self.notice = Some(error);
                }
            }
            Msg::RenameInput(text) => self.rename_input = text,
            Msg::RenameFile(tool, index) => self.rename_row(tool, index),
            Msg::OpenSelection(tool) => self.selecting = Some(tool),
            Msg::OpenDeselection(tool) => self.deselecting = Some(tool),
            Msg::CloseSelection => {
                self.selecting = None;
                self.deselecting = None;
            }
            Msg::Deselect(tool, mode) => {
                self.deselecting = None;
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.deselect(mode);
                }
            }
            Msg::Select(tool, mode) => {
                self.selecting = None;
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.select_mode(mode, tool.grouped());
                }
            }
            Msg::AskDelete(tool) => {
                self.delete_summary = self
                    .scan_state(tool)
                    .filter(|_| tool == Tool::FileSearch)
                    .and_then(crate::ToolState::removal_summary);
                self.confirming = Some(tool);
            }
            Msg::CancelDelete => {
                self.confirming = None;
                self.delete_summary = None;
            }
            Msg::ConfirmDelete(tool) => {
                self.confirming = None;
                self.delete_summary = None;
                return self.remove_checked(tool);
            }
            Msg::AskDiskDelete(index) => {
                self.menu = None;
                self.confirming_disk = self
                    .scan_state(Tool::DiskUsage)
                    .and_then(|state| state.rows.get(index))
                    .map(|row| (row.path.clone(), row.title.clone()));
            }
            Msg::CancelDiskDelete => self.confirming_disk = None,
            Msg::ConfirmDiskDelete => {
                if let Some((path, name)) = self.confirming_disk.take() {
                    return self.remove_disk_entry(path, name);
                }
            }
            Msg::DiskRemoved(name, removed) => {
                self.batch = None;
                if let Some(state) = self.scans.get_mut(&Tool::DiskUsage) {
                    state.forget(&removed.done);
                    state.summary = scan::disk_deleted_text(&name, &removed);
                    self.status_tool = Some(Tool::DiskUsage);
                }
            }
            Msg::Fix(tool) => self.confirming_fix = Some(tool),
            Msg::CancelFix => self.confirming_fix = None,
            Msg::ConfirmFix(tool) => {
                self.confirming_fix = None;
                return self.fix_checked(tool);
            }
            Msg::DismissFailures => self.failures.clear(),
            Msg::BatchProgress(done, total) => {
                if let Some(batch) = &mut self.batch {
                    batch.done = done;
                    batch.total = total;
                }
            }
            Msg::StopBatch => {
                if let Some(batch) = &self.batch {
                    batch.stop.store(true, Ordering::Relaxed);
                }
            }
            Msg::Fixed(tool, fixed) => {
                self.batch = None;
                self.failures.clone_from(&fixed.errors);
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.forget(&fixed.done);
                    state.summary = scan::outcome_text(Outcome::of_fix(tool), &fixed);
                    self.status_tool = Some(tool);
                }
            }
            Msg::Removed(tool, removed) => {
                self.batch = None;
                self.failures.clone_from(&removed.errors);
                if let Some(state) = self.scans.get_mut(&tool) {
                    state.forget(&removed.done);
                    state.summary = if tool == Tool::FileSearch {
                        scan::search_deleted_text(&removed)
                    } else {
                        scan::outcome_text(Outcome::Deleted, &removed)
                    };
                    self.status_tool = Some(tool);
                }
            }
            Msg::ToggleDirsPopup(popup) => self.toggle_dirs_popup(popup),
            Msg::CloseDirsPopup => self.dirs_popup = None,
            Msg::Licenses(open) => self.licenses = open,
            Msg::Back => return self.back(),
            Msg::OpenEditMenu(field) => self.edit_menu = Some(field),
            Msg::CloseEditMenu => self.edit_menu = None,
            Msg::EditMenuPressedAway(field) => {
                self.edit_menu = None;
                self.edit_menu_pressed_away = Some((field, Instant::now()));
            }
            Msg::ToggleEditMenu(field) => {
                let closed_by_this_tap = self
                    .edit_menu_pressed_away
                    .take()
                    .is_some_and(|(away, when)| away == field && when.elapsed() < TAP_MAX);
                if !closed_by_this_tap {
                    self.edit_menu = Some(field);
                }
            }
            Msg::EditSelect(field, anchor, caret) => {
                self.edit_menu = None;
                return Task::select_text(field.as_str(), anchor, caret);
            }
            Msg::EditAction(field, action) => {
                if action != EditAction::SelectAll {
                    self.edit_menu = None;
                }
                return action.task(&field);
            }
            Msg::OpenPathEdit(which, path) => {
                self.path_input = crate::dirs::without_newlines(&path);
                self.path_enter_error = false;
                self.path_edit = Some(which);
            }
            Msg::ClosePathEdit => self.path_edit = None,
            Msg::PathInput(text) => {
                self.path_input = crate::dirs::without_newlines(&text);
                self.path_enter_error = false;
            }
            Msg::PathSubmit => self.path_enter_error = true,
            Msg::AddPath(which) => self.add_typed_path(which),
            Msg::RemovePath(which, index) => self.remove_path(which, index),
            Msg::OpenPath(which, index) => {
                if let Some(Err(error)) = self.paths(which).get(index).map(|path| open::open_directory(path)) {
                    self.notice = Some(error);
                }
            }
            Msg::ToggleReferenced(index) => self.toggle_referenced(index),
            Msg::ToggleVolume(which, index) => self.toggle_volume(which, index),
            Msg::Browse(which, start) => return self.browse(which, start),
            Msg::Picked(which, answer) => self.picked(which, answer),
            Msg::Flip(setting) => match setting {
                Setting::UseCache => self.prefs.use_cache = !self.prefs.use_cache,
                Setting::Recursive => self.prefs.recursive = !self.prefs.recursive,
                Setting::IgnoreHidden => self.prefs.ignore_hidden = !self.prefs.ignore_hidden,
                Setting::Notify => self.prefs.notify = !self.prefs.notify,
                Setting::IgnoreSameSize => self.prefs.ignore_same_size = !self.prefs.ignore_same_size,
                Setting::IgnoreSameResolution => {
                    self.prefs.ignore_same_resolution = !self.prefs.ignore_same_resolution;
                }
                Setting::NameUppercaseExt => self.prefs.name_uppercase_ext = !self.prefs.name_uppercase_ext,
                Setting::NameEmoji => self.prefs.name_emoji = !self.prefs.name_emoji,
                Setting::NameSpaces => self.prefs.name_spaces = !self.prefs.name_spaces,
                Setting::NameNonAscii => self.prefs.name_non_ascii = !self.prefs.name_non_ascii,
                Setting::NameDuplicated => self.prefs.name_duplicated = !self.prefs.name_duplicated,
                Setting::MusicTitle => self.prefs.music_title = !self.prefs.music_title,
                Setting::MusicArtist => self.prefs.music_artist = !self.prefs.music_artist,
                Setting::MusicYear => self.prefs.music_year = !self.prefs.music_year,
                Setting::MusicLength => self.prefs.music_length = !self.prefs.music_length,
                Setting::MusicGenre => self.prefs.music_genre = !self.prefs.music_genre,
                Setting::MusicBitrate => self.prefs.music_bitrate = !self.prefs.music_bitrate,
                Setting::MusicApproximate => self.prefs.music_approximate = !self.prefs.music_approximate,
                Setting::AccurateCategories => self.prefs.accurate_categories = !self.prefs.accurate_categories,
                Setting::IgnoreExcludedItems => self.prefs.ignore_excluded_items = !self.prefs.ignore_excluded_items,
                Setting::GalleryCover => {
                    self.prefs.gallery_cover = !self.prefs.gallery_cover;
                    return self.remake_thumbnails(!self.prefs.gallery_cover);
                }
                Setting::Broken(kind) => self.prefs.broken.flip(kind),
                Setting::NotifyOnlyBackground => {
                    self.prefs.notify_only_background = !self.prefs.notify_only_background;
                }
                Setting::DarkTheme => {
                    self.prefs.dark = !self.prefs.dark;
                    return Task::set_theme(look::theme(self.prefs.dark));
                }
            },
            Msg::Gallery(on) => self.gallery = on,
            Msg::OpenCompare(tool) => return self.start_compare(tool),
            Msg::OpenCompareGroup(tool, group) => return self.start_compare_group(tool, group),
            Msg::CloseCompare => self.compare = None,
            Msg::CompareSwap => self.compare_swap(),
            Msg::CompareMode(mode) => return self.compare_mode(mode),
            Msg::CompareSlider(value) => {
                if let Some(compare) = &mut self.compare {
                    compare.slider = value;
                }
            }
            Msg::Diff(diff) => self.diff = diff.or(self.diff.take()),
            Msg::CompareGroup(next) => return self.compare_group(next),
            Msg::CompareSet(side, position) => return self.compare_set(side, position),
            Msg::CompareInfo => self.compare_info(),
            Msg::OpenLanguages(open) => self.choosing_language = open,
            Msg::Language(index) => {
                self.choosing_language = false;
                self.prefs.language = i18n::language_tag(index).to_owned();
                self.apply_language();
            }
            Msg::SettingsTab(tab) => {
                self.settings_tab = tab;
                if tab == SettingsTab::Info && self.source == Source::Real {
                    return Task::run(cache::measure);
                }
            }
            Msg::MinSize(index) => self.prefs.min_size = index.min(MIN_SIZES.len() - 1),
            Msg::Filter(field, text) | Msg::FilterCommit(field, text) => *self.prefs.filter_mut(field) = text,
            Msg::Pick(choice, index) => self.prefs.choices.set(choice, index),
            Msg::Resized(width, height) => self.prefs.window = Some((width, height)),
            Msg::Window(window) => return self.window_changed_update(&window),
            Msg::Focus(focused) => {
                self.focused = focused;
                if focused {
                    self.files_access = self.query_files_access();
                    self.notifications_enabled = self.query_notifications();
                }
            }
            Msg::MaxSize(index) => self.prefs.max_size = index.min(MAX_SIZES.len() - 1),
        }
        Task::none()
    }
}

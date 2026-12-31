use zelazo::{
    app::App,
    protocol::Server,
    shell::{
        WindowOptions,
        cli::{self, CliError, Common, Mode},
        run_app,
    },
    test::Harness,
};

use crate::{Cedinia, Msg, PathList, Screen, data::Tool, keys, look, selection::SelectMode};

pub const USAGE: &str = "usage:
  cedinia [--gui] [--mock [--results N]] [--stdio | --control SOCKET] [--capture DIR] [--window WxH]
    Cedinia in a phone sized window; it scans the disk with czkawka_core and deletes real files. With --mock the
    results are made up and nothing on disk is touched; --results N makes every scan find N of them (default a small
    sample); --capture DIR writes the messages handled with their time and every frame with its stage times into DIR
  cedinia --png FILE [--screen NAME] [--tool N] [--light] [--scroll PIXELS] [--scan FOLDER] [--window WxH]
    one picture of the mock after a scan: --screen is home, tool, selected, selection, menu, delete, disk_delete, directories, settings or folder (inside the first folder of the disk usage tool, --tool 13)
    (default home; also settings_tools, settings_light, info, info_tested (with the result of the file access test), gallery (with --tool 6) and polish, the settings in Polish with the sheet of languages open); failures (the dialog of failed deletes), clear_confirm and logs_saved (the dialogs of the info tab), info_tested shows the result dialog of the file access test, deleting (the progress dialog), scanning and scanning_indeterminate (the strip of a running scan), licenses (the popup of the third-party licenses), dirs_volumes, dirs_custom and dirs_edit (the panels of the directories screen); --light draws the light theme; --lang TAG shows the texts in that language (pl, de, ...); --scroll scrolls the list of the home screen or of the results; --scan FOLDER scans the folder with the real backend where the scan of a tool is shown (the mock otherwise); --tool N (0 to 13, in the order of the home screen) chooses the tool of tool, selected and delete
  cedinia --stdio | --mcp [--real] [--window WxH]    control protocol on stdin and stdout
  cedinia --explore SEED [--explore-steps N]    the explorer without a window, on the mock";

const CACHE_SAMPLE: u64 = 12 << 20;

/// A phone in portrait, in logical pixels.
const PHONE: (u32, u32) = (400, 800);

zelazo::ir::named_enum! {
    enum Flag: "option" {
        Tool => "--tool",
        Screen => "--screen",
        Mock => "--mock",
        Real => "--real",
        Light => "--light",
        Scroll => "--scroll",
        Scan => "--scan",
        Lang => "--lang",
        Results => "--results",
        Capture => "--capture",
    }
}

zelazo::ir::named_enum! {
    /// The states `--screen` takes.
    enum Pose: "screen" {
        Home => "home",
        Tool => "tool",
        Idle => "idle",
        Selected => "selected",
        Delete => "delete",
        Sheet => "selection",
        DeselectSheet => "deselection",
        Menu => "menu",
        DiskDelete => "disk_delete",
        Directories => "directories",
        Settings => "settings",
        SettingsTools => "settings_tools",
        SettingsNotifications => "settings_notifications",
        SettingsLight => "settings_light",
        Polish => "polish",
        Info => "info",
        InfoTested => "info_tested",
        Licenses => "licenses",
        Gallery => "gallery",
        Compare => "compare",
        CompareSplit => "compare_split",
        CompareOverlay => "compare_overlay",
        CompareDiff => "compare_diff",
        CompareInfo => "compare_info",
        Folder => "folder",
        DirsVolumes => "dirs_volumes",
        DirsCustom => "dirs_custom",
        DirsEdit => "dirs_edit",
        DirCheck => "dir_check",
        DirCheckDone => "dir_check_done",
        Failures => "failures",
        ClearConfirm => "clear_confirm",
        LogsSaved => "logs_saved",
        Deleting => "deleting",
        Stopping => "stopping",
        Permission => "permission",
        Scanning => "scanning",
        ScanningIndeterminate => "scanning_indeterminate",
    }
}

#[derive(Default)]
struct Options {
    common: Common,
    tool: usize,
    pose: Option<Pose>,
    mock: bool,
    real: bool,
    light: bool,
    scroll: f32,
    scan: Option<String>,
    lang: Option<String>,
    results: usize,
    capture: Option<std::path::PathBuf>,
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, CliError> {
    let mut args = args.into_iter();
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        if options.common.take(&arg, &mut args)? {
            continue;
        }
        match cli::own::<Flag>(&arg)? {
            Flag::Tool => {
                options.tool = Some(cli::parsed::<usize>(&arg, &mut args)?)
                    .filter(|tool| *tool < Tool::ALL.len())
                    .ok_or_else(|| CliError::Usage(format!("--tool takes 0 to {}", Tool::ALL.len() - 1)))?;
            }
            Flag::Screen => options.pose = Some(cli::parsed(&arg, &mut args)?),
            Flag::Mock => options.mock = true,
            Flag::Real => options.real = true,
            Flag::Light => options.light = true,
            Flag::Scroll => options.scroll = cli::parsed(&arg, &mut args)?,
            Flag::Scan => options.scan = Some(cli::parsed(&arg, &mut args)?),
            Flag::Lang => options.lang = Some(cli::parsed(&arg, &mut args)?),
            Flag::Results => options.results = cli::parsed(&arg, &mut args)?,
            Flag::Capture => options.capture = Some(std::path::PathBuf::from(cli::value(&arg, &mut args)?)),
        }
    }
    if options.mock && options.real {
        return Err(CliError::Usage("--mock and --real exclude each other".to_owned()));
    }
    Ok(options)
}

/// The mock after a scan of `tool`, in the state `pose` names.
fn still(tool: Tool, pose: Pose, scan: Option<&str>) -> Cedinia {
    let mut app = Cedinia::mock();
    if let Some(folder) = scan {
        app.prefs.included = vec![folder.to_owned()];
    }
    drop(app.update(Msg::Open(tool)));
    if matches!(
        pose,
        Pose::Tool
            | Pose::Selected
            | Pose::Delete
            | Pose::Sheet
            | Pose::DeselectSheet
            | Pose::Menu
            | Pose::DiskDelete
            | Pose::Gallery
            | Pose::Compare
            | Pose::CompareSplit
            | Pose::CompareOverlay
            | Pose::CompareDiff
            | Pose::CompareInfo
            | Pose::Folder
    ) {
        match scan {
            Some(_) => app.finish_real_scan(tool),
            None => app.finish_mock_scan(tool),
        }
    }
    match pose {
        Pose::Home => app.screen = Screen::Home,
        Pose::Tool | Pose::Idle => {}
        Pose::Selected => drop(app.update(Msg::Select(tool, SelectMode::ExceptOne))),
        Pose::Sheet => drop(app.update(Msg::OpenSelection(tool))),
        Pose::DeselectSheet => drop(app.update(Msg::OpenDeselection(tool))),
        Pose::Failures => {
            let errors = (1..=12)
                .map(|index| format!("/storage/DCIM/photo_{index}.jpg\n  Permission denied"))
                .collect();
            drop(app.update(Msg::Removed(
                tool,
                crate::removal::Removed {
                    done: Vec::new(),
                    errors,
                },
            )));
        }
        Pose::Scanning | Pose::ScanningIndeterminate => {
            drop(app.update(Msg::StartScan(tool)));
            let id = app.scan_state(tool).and_then(|state| match state.phase {
                crate::Phase::Scanning(id) => Some(id),
                _ => None,
            });
            if let Some(id) = id {
                let percent = (pose == Pose::Scanning).then_some(42);
                let label = "Analyzed partial hash of 50/100 files".to_owned();
                drop(app.update(Msg::Progress(tool, id, crate::backend::Stage { label, percent })));
            }
        }
        Pose::Permission => app.permission_popup = true,
        Pose::Stopping => {
            drop(app.update(Msg::StartScan(tool)));
            drop(app.update(Msg::StopScan(tool)));
        }
        Pose::Deleting => {
            app.batch = Some(crate::Batch {
                done: 3,
                total: 12,
                stop: Default::default(),
            });
        }
        Pose::Menu => {
            drop(app.update(Msg::OpenMenu(tool, 1)));
            make_preview_now(&mut app, tool, 1);
        }
        Pose::Compare | Pose::CompareSplit | Pose::CompareOverlay | Pose::CompareDiff | Pose::CompareInfo => {
            drop(app.update(Msg::OpenCompare(tool)));
            let mode = match pose {
                Pose::CompareSplit => crate::compare::Mode::Split,
                Pose::CompareOverlay => crate::compare::Mode::Overlay,
                Pose::CompareDiff => crate::compare::Mode::Diff,
                _ => crate::compare::Mode::Side,
            };
            drop(app.update(Msg::CompareMode(mode)));
            if pose == Pose::CompareInfo {
                drop(app.update(Msg::CompareInfo));
            }
            let rows = app
                .compare
                .and_then(|compare| app.scan_state(tool).and_then(|state| compare.rows(state)));
            if let Some((left, right)) = rows {
                make_preview_now(&mut app, tool, left);
                make_preview_now(&mut app, tool, right);
                make_diff_now(&mut app, tool, left, right);
            }
        }
        Pose::Gallery => app.gallery = true,
        Pose::Folder => {
            for _ in 0..2 {
                drop(app.update(Msg::DiskEnter(0)));
            }
        }
        Pose::Delete => {
            drop(app.update(Msg::Select(tool, SelectMode::ExceptOne)));
            drop(app.update(Msg::AskDelete(tool)));
        }
        Pose::DiskDelete => {
            drop(app.update(Msg::DiskEnter(0)));
            drop(app.update(Msg::AskDiskDelete(1)));
        }
        Pose::Directories => drop(app.update(Msg::Show(Screen::Directories))),
        Pose::DirsVolumes | Pose::DirsCustom | Pose::DirsEdit => {
            if scan.is_some() {
                app.source = crate::Source::Real;
            }
            drop(app.update(Msg::Show(Screen::Directories)));
            match pose {
                Pose::DirsVolumes => drop(app.update(Msg::ToggleDirsPopup(crate::DirsPopup::Volumes))),
                Pose::DirsCustom => drop(app.update(Msg::ToggleDirsPopup(crate::DirsPopup::CustomPaths))),
                _ => drop(app.update(Msg::OpenPathEdit(
                    PathList::Included,
                    "/storage/emulated/0/DCIM".to_owned(),
                ))),
            }
        }
        Pose::DirCheck => {
            drop(app.update(Msg::Show(Screen::Directories)));
            drop(app.update(Msg::OpenDirCheck));
        }
        Pose::DirCheckDone => {
            drop(app.update(Msg::Show(Screen::Directories)));
            drop(app.update(Msg::OpenDirCheck));
            app.dir_check = Some(crate::dircheck::DirCheck::Done(crate::dircheck::MOCK_STATS));
        }
        Pose::Settings => app.screen = Screen::Settings,
        Pose::SettingsNotifications => {
            app.screen = Screen::Settings;
            app.notifications_enabled = Some(false);
        }
        Pose::SettingsTools => {
            app.screen = Screen::Settings;
            app.settings_tab = crate::SettingsTab::Tools;
            app.prefs.min_size = 2;
        }
        Pose::Info | Pose::InfoTested => {
            app.screen = Screen::Settings;
            app.settings_tab = crate::SettingsTab::Info;
            app.cache_bytes = Some(CACHE_SAMPLE);
            app.thumbnail_bytes = Some(0);
            if pose == Pose::InfoTested {
                drop(app.update(Msg::RunAccessTest));
                drop(app.update(Msg::AccessTestDone(crate::access::MOCK_REPORT)));
            }
        }
        Pose::ClearConfirm | Pose::LogsSaved => {
            app.screen = Screen::Settings;
            app.settings_tab = crate::SettingsTab::Info;
            app.cache_bytes = Some(CACHE_SAMPLE);
            app.thumbnail_bytes = Some(0);
            if pose == Pose::ClearConfirm {
                app.confirm_clear = Some(crate::Clear::Cache);
            } else {
                app.log_export = Some(Ok("/home/user/Downloads/cedinia_logs".to_owned()));
            }
        }
        Pose::Licenses => {
            app.screen = Screen::Settings;
            app.settings_tab = crate::SettingsTab::Info;
            app.licenses = true;
        }
        Pose::Polish => {
            drop(app.update(Msg::Language(1)));
            app.screen = Screen::Settings;
            app.choosing_language = true;
        }
        Pose::SettingsLight => {
            app.screen = Screen::Settings;
            app.prefs.dark = false;
        }
    }
    app
}

pub fn harness(app: Cedinia, size: (u32, u32)) -> Harness<Cedinia> {
    let dark = app.prefs.dark;
    Harness::new(app)
        .size(size.0, size.1)
        .theme(look::theme(dark))
        .assets(look::assets())
}

/// Runs the command line; the result is what to print, empty when stdout carried the protocol.
pub fn run(args: impl IntoIterator<Item = String>) -> Result<String, CliError> {
    run_parsed(args).map_err(|error| error.with_usage(USAGE))
}

fn run_parsed(args: impl IntoIterator<Item = String>) -> Result<String, CliError> {
    let options = parse(args)?;
    if options.common.help {
        return Ok(USAGE.to_owned());
    }
    let mut size = options.common.size.unwrap_or(PHONE);
    let mode = options.common.mode()?;
    if let Some(dir) = &options.capture {
        if !matches!(mode, Mode::Window { .. }) {
            return Err(CliError::Usage(
                "--capture records a window, without --png, --stdio or --mcp".to_owned(),
            ));
        }
        let args: Vec<String> = std::env::args().skip(1).collect();
        crate::capture::start(dir, &args)
            .map_err(|error| CliError::Usage(format!("--capture {}: {error}", dir.display())))?;
    }
    if let Mode::Window { control, debug_overlay } = mode {
        let window = crate::bundled_font::apply(WindowOptions {
            title: format!("Cedinia {}", crate::VERSION),
            control,
            debug_overlay,
            slow_frame: options.capture.is_some().then_some(zelazo::shell::SlowFrameWatch {
                threshold: std::time::Duration::ZERO,
                report: crate::capture::frame,
            }),
            ..options.common.window_options()
        });
        let app = if options.mock {
            let mut app = Cedinia::mock();
            app.mock_results = options.results;
            app
        } else {
            Cedinia::persistent()
        };
        if options.common.size.is_none() {
            size = app.prefs.window.unwrap_or(size);
        }
        let dark = app.prefs.dark;
        run_app(app, window, move |harness| {
            Server::new(
                harness
                    .size(size.0, size.1)
                    .theme(look::theme(dark))
                    .assets(look::assets()),
            )
        })?;
        return Ok(String::new());
    }
    let tool = Tool::ALL.get(options.tool).copied().unwrap_or(Tool::DuplicateFiles);
    let (pose, real, light, scroll) = (
        options.pose.unwrap_or(Pose::Home),
        options.real,
        options.light,
        options.scroll,
    );
    let lang = options.lang.clone();
    let start = move || {
        let mut app = if real && options.pose.is_none() {
            Cedinia::real()
        } else {
            still(tool, pose, options.scan.as_deref())
        };
        if light {
            app.prefs.dark = false;
        }
        if let Some(tag) = &lang {
            drop(app.update(Msg::Language(crate::i18n::language_index(tag))));
        }
        let mut harness = harness(app, size);
        if scroll != 0.0 {
            let list = match pose {
                Pose::Home => keys::HOME_LIST.to_owned(),
                Pose::Info | Pose::InfoTested => keys::SETTINGS_INFO.to_owned(),
                Pose::Settings => keys::SETTINGS_LIST.to_owned(),
                Pose::SettingsTools => keys::SETTINGS_TOOLS.to_owned(),
                _ => keys::results(tool),
            };
            drop(harness.scroll(list.as_str(), 0.0, scroll));
        }
        harness
    };
    match mode {
        Mode::Serve(how) => cli::serve(Server::new(start()), how).map(|()| String::new()),
        Mode::Picture(path) => cli::picture(start(), &path),
        Mode::Film(request) => cli::film_plain(start, &request),
        Mode::Explore(request) => cli::explore_shrinking(start, &request, cli::Data::Mock),
        Mode::Ask(request) => cli::ask(&request),
        Mode::SessionSummary(path) => cli::session_summary(&path),
        Mode::Window { .. } => Err(CliError::Usage("choose --png FILE or one of --stdio, --mcp".to_owned())),
    }
}

/// Makes the preview of a row in place, where a picture is taken before any task could run.
fn make_preview_now(app: &mut Cedinia, tool: Tool, index: usize) {
    let path = app
        .scan_state(tool)
        .and_then(|state| state.rows.get(index))
        .map(|row| row.path.clone());
    if let Some(path) = path {
        let preview = crate::thumbs::make_preview(app.source, &path);
        drop(app.update(Msg::Preview(path, preview)));
    }
}

fn make_diff_now(app: &mut Cedinia, tool: Tool, left: usize, right: usize) {
    let paths = app
        .scan_state(tool)
        .and_then(|state| Some((state.rows.get(left)?.path.clone(), state.rows.get(right)?.path.clone())));
    if let Some((left, right)) = paths {
        drop(app.update(Msg::Diff(crate::diff::make(app.source, &left, &right))));
    }
}

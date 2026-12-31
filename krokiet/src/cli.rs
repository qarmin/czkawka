use czkawka_core::common::basic_gui_cli::process_cli_args;
use zelazo::{
    app::App,
    protocol::Server,
    shell::{
        SlowFrameWatch, WindowOptions,
        cli::{self, CliError, Common, Mode},
        run_app,
    },
    test::Harness,
};

use crate::{
    Krokiet, Msg, Screen,
    data::Tool,
    options::{General, Switch},
    states::State,
    theme,
    widgets::icons,
};

pub const USAGE: &str = "usage:
  krokiet [--gui] [--mock] [--stdio | --control SOCKET] [--debug-overlay] [--window WxH]
    Krokiet in a window; it scans the disk with czkawka_core and acts on real files. With --mock the results are made
    up and nothing on disk is touched; --results N then makes a scan of duplicates find N generated files (default
    1 000 000, 0 for the small sample; also in the duplicates' tool settings: Mock results)
  --capture DIR    with a window: writes the messages handled (what was clicked or typed, with how long each took) and every frame with its stage times into DIR; `just capture` also profiles it
  --real    with --stdio, --mcp or --png: the real application instead of the mock (the explorer always uses the mock)
  krokiet --png FILE [--tool N | --state NAME] [--light] [--window WxH]
    one picture after a scan of tool N (0 to 15, default 0), or of a state named as the screenshots of the original:
    start, duplicates, row_selected, checked, select_popup, context_menu, delete_popup, sort_popup, info_panel,
    empty_folders, big_files, empty_files, settings, settings_search, settings_tools, settings_cache, tool_settings, scanning, disk_usage, disk_usage_scanned, disk_rings, disk_zoomed, about, diagnostic, compare, scope, scope_overridden, settings_changed, folder_set_name
  krokiet --stdio | --mcp [--window WxH]    control protocol on stdin and stdout
  krokiet --png FILE --gallery PAGE
    the widget gallery, every widget in every state, one of its pages (0 to 4); also with --stdio, --explore
  krokiet --list-states    the names --state takes, one a line
  krokiet --explore SEED [--explore-steps N] [--explore-report DIR] [--explore-deny KEY]...    the explorer without a window: only what a user can reach, checked after every step";

/// What a scan of duplicates finds in a window unless `--results` says otherwise: enough to feel the speed.
const GUI_RESULTS: usize = 1_000_000;
const DEFAULT_SIZE: (u32, u32) = (1100, 760);
/// The size Krokiet opens with when no preset saved one.
const REAL_WINDOW_SIZE: (u32, u32) = (800, 600);
const MIN_WINDOW_SIZE: (u32, u32) = (700, 500);

/// Krokiet's flags that take a value.
const KROKIET_VALUE_FLAGS: [&str; 8] = [
    "-e",
    "--exclude",
    "-r",
    "--referenced",
    "-t",
    "--tool",
    "-p",
    "--preset",
];
/// Krokiet's flags without a value; `-h` stays with the shared ones.
const KROKIET_FLAGS: [&str; 10] = [
    "-s",
    "--scan",
    "-x",
    "--exit",
    "-c",
    "--cache",
    "-C",
    "--config",
    "-v",
    "--version",
];

zelazo::ir::named_enum! {
    /// Krokiet's own options; the shared ones are [`Common`]'s.
    enum Flag: "option" {
        Tool => "--tool",
        State => "--state",
        Results => "--results",
        Mock => "--mock",
        Light => "--light",
        Real => "--real",
        ListStates => "--list-states",
        Gallery => "--gallery",
        Capture => "--capture",
    }
}

#[derive(Default)]
struct Options {
    common: Common,
    tool: usize,
    state: Option<State>,
    results: Option<usize>,
    list_states: bool,
    mock: bool,
    light: bool,
    real: bool,
    gallery: Option<usize>,
    capture: Option<std::path::PathBuf>,
    /// What Krokiet's own command line takes: folders, `-e`, `-r`, `-t`, `-p`, `-s`, `-x`, `-c`, `-C`, `-v`.
    krokiet_args: Vec<String>,
}

fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, CliError> {
    let mut args = args.into_iter();
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        if KROKIET_VALUE_FLAGS.contains(&arg.as_str()) {
            let value = cli::value(&arg, &mut args)?;
            if arg == "--tool" && value.parse::<usize>().is_ok() {
                options.tool = Some(value.parse().unwrap_or_default())
                    .filter(|tool| *tool < Tool::ALL.len())
                    .ok_or_else(|| CliError::Usage(format!("--tool takes 0 to {}", Tool::ALL.len() - 1)))?;
            } else {
                options.krokiet_args.extend([arg, value]);
            }
            continue;
        }
        if KROKIET_FLAGS.contains(&arg.as_str()) || !arg.starts_with('-') {
            options.krokiet_args.push(arg);
            continue;
        }
        if options.common.take(&arg, &mut args)? {
            continue;
        }
        match cli::own::<Flag>(&arg)? {
            Flag::Tool => {
                options.tool = Some(cli::parsed::<usize>(&arg, &mut args)?)
                    .filter(|tool| *tool < Tool::ALL.len())
                    .ok_or_else(|| CliError::Usage(format!("--tool takes 0 to {}", Tool::ALL.len() - 1)))?;
            }
            Flag::State => options.state = Some(cli::parsed(&arg, &mut args)?),
            Flag::Results => options.results = Some(cli::parsed(&arg, &mut args)?),
            Flag::ListStates => options.list_states = true,
            Flag::Mock => options.mock = true,
            Flag::Light => options.light = true,
            Flag::Real => options.real = true,
            Flag::Capture => options.capture = Some(std::path::PathBuf::from(cli::value(&arg, &mut args)?)),
            Flag::Gallery => {
                options.gallery = Some(
                    Some(cli::parsed::<usize>(&arg, &mut args)?)
                        .filter(|page| *page < crate::GALLERY_PAGES.len())
                        .ok_or_else(|| {
                            CliError::Usage(format!(
                                "--gallery takes a page, 0 to {}",
                                crate::GALLERY_PAGES.len() - 1
                            ))
                        })?,
                );
            }
        }
    }
    if options.mock && options.real {
        return Err(CliError::Usage("--mock and --real exclude each other".to_owned()));
    }
    if options.common.theme.is_some() {
        return Err(CliError::Usage(
            "Krokiet has its own theme, --theme does not apply".to_owned(),
        ));
    }
    Ok(options)
}

/// Krokiet after a scan of `tool`, as the screenshots of the original show it.
pub fn still(tool: Tool) -> Krokiet {
    let mut krokiet = Krokiet::mock();
    drop(krokiet.update(Msg::Show(Screen::Tool(tool))));
    krokiet.scan_now();
    krokiet
}

/// The harness Krokiet runs in: its theme and its icons.
pub fn harness(app: Krokiet, size: (u32, u32)) -> Harness<Krokiet> {
    Harness::new(app)
        .size(size.0, size.1)
        .theme(theme())
        .assets(icons::assets().or(crate::compare_images::store().clone().or(crate::pictures::pictures())))
}

/// Runs the command line; the result is what to print, empty when stdout carried the protocol.
pub fn run(args: impl IntoIterator<Item = String>) -> Result<String, CliError> {
    run_parsed(args).map_err(|error| {
        #[cfg(windows)]
        show_startup_error(&error);
        error.with_usage(USAGE)
    })
}

/// The application has no console on Windows, so a window that cannot open would fail without a word.
#[cfg(windows)]
fn show_startup_error(error: &CliError) {
    if let CliError::Window(error) = error {
        log::error!("Error during creating main window: {error}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(crate::widgets::i18n::tr("Critical Error During App Startup"))
            .set_description(error.to_string())
            .show();
    }
}

fn run_parsed(args: impl IntoIterator<Item = String>) -> Result<String, CliError> {
    let options = parse(args)?;
    if options.common.help {
        return Ok(USAGE.to_owned());
    }
    if options.list_states {
        return Ok(State::ALL
            .iter()
            .map(|state| state.as_str())
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let size = options.common.size.unwrap_or(DEFAULT_SIZE);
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
            title: format!("Krokiet {}", crate::VERSION),
            app_id: Some(crate::APP_ID.to_owned()),
            app_name: Some("Krokiet".to_owned()),
            control,
            debug_overlay,
            icon: crate::pictures::window_icon(),
            min_size: Some(MIN_WINDOW_SIZE),
            slow_frame: options.capture.is_some().then_some(SlowFrameWatch {
                threshold: std::time::Duration::ZERO,
                report: crate::capture::frame,
            }),
            ..options.common.window_options()
        });
        let app = if options.mock {
            let mut app = Krokiet::mock();
            app.set_mock_results(options.results.unwrap_or(GUI_RESULTS));
            app
        } else {
            crate::logging::init();
            #[cfg(target_os = "macos")]
            crate::notifications::set_macos_sender();
            let mut app = Krokiet::real_with_saved_settings();
            if let Some(cli) = process_cli_args("Krokiet", "krokiet", options.krokiet_args.clone()) {
                app.apply_cli(&cli);
            }
            app
        };
        let dark = app.settings.is_on(Switch::General(General::DarkTheme));
        let saved = (!options.mock && options.common.size.is_none())
            .then(crate::base_config::saved_window_size)
            .flatten();
        let unsaved = if options.mock || options.common.size.is_some() {
            size
        } else {
            REAL_WINDOW_SIZE
        };
        let size = saved.unwrap_or(unsaved);
        crate::EXIT_AFTER_CLOSE.store(true, std::sync::atomic::Ordering::Relaxed);
        run_app(app, window, move |harness| {
            Server::new(
                harness
                    .size(size.0, size.1)
                    .theme(crate::widgets::theme(dark))
                    .assets(icons::assets().or(crate::compare_images::store().clone().or(crate::pictures::pictures()))),
            )
        })?;
        return Ok(String::new());
    }
    let tool = Tool::ALL.get(options.tool).copied().unwrap_or(Tool::DuplicateFiles);
    let (state, results, gallery) = (options.state, options.results, options.gallery);
    if options.real && (state.is_some() || matches!(mode, Mode::Explore(_))) {
        return Err(CliError::Usage(
            "--real needs a window, --stdio or --mcp; pictures of states and the explorer use the mock".to_owned(),
        ));
    }
    let real = options.real;
    let light = options.light;
    let film = matches!(mode, Mode::Film(_));
    let start = || {
        let app = match state {
            _ if gallery.is_some() => {
                let mut app = Krokiet::mock();
                app.gallery = gallery;
                app
            }
            Some(state) => state.build(),
            None if results.is_some_and(|count| count > 0) => {
                let mut app = Krokiet::mock();
                app.set_mock_results(results.unwrap_or_default());
                if !film {
                    app.scan_now();
                }
                app
            }
            None if real => Krokiet::real(),
            None => still(tool),
        };
        if light {
            let mut app = app;
            drop(app.update(Msg::Switch(Switch::General(General::DarkTheme))));
            return Harness::new(app)
                .size(size.0, size.1)
                .theme(crate::widgets::theme(false))
                .assets(icons::assets().or(crate::compare_images::store().clone().or(crate::pictures::pictures())));
        }
        harness(app, size)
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

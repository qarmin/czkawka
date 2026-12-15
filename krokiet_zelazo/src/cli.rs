use krokiet_zelazo_widgets::icons;
use zelazo::{
    app::App,
    protocol::Server,
    shell::{
        SlowFrame, WindowOptions,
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
};

pub const USAGE: &str = "usage:
  krokiet_zelazo [--gui] [--mock] [--stdio | --control SOCKET] [--debug-overlay] [--window WxH]
    Krokiet in a window; it scans the disk with czkawka_core and acts on real files. With --mock the results are made
    up and nothing on disk is touched; --results N then makes a scan of duplicates find N generated files (default
    1 000 000, 0 for the small sample; also in the duplicates' tool settings: Mock results)
  --capture DIR    with a window: writes the messages handled (what was clicked or typed, with how long each took) and every frame with its stage times into DIR; `just capture` also profiles it
  --real    with --stdio, --mcp or --png: the real application instead of the mock (the explorer always uses the mock)
  krokiet_zelazo --png FILE [--tool N | --state NAME] [--window WxH]
    one picture after a scan of tool N (0 to 15, default 0), or of a state named as the screenshots of the original:
    start, duplicates, row_selected, checked, select_popup, context_menu, delete_popup, sort_popup, info_panel,
    empty_folders, big_files, empty_files, settings, settings_search, settings_tools, settings_cache, tool_settings, scanning, disk_usage, disk_usage_scanned, disk_rings, disk_zoomed, about, compare
  krokiet_zelazo --stdio | --mcp [--window WxH]    control protocol on stdin and stdout
  krokiet_zelazo --png FILE --gallery PAGE
    the widget gallery, every widget in every state, one of its pages (0 to 4); also with --stdio, --explore
  krokiet_zelazo --list-states    the names --state takes, one a line
  krokiet_zelazo --explore SEED [--explore-steps N] [--explore-report DIR] [--explore-deny KEY]...    the explorer without a window: only what a user can reach, checked after every step";

/// What a scan of duplicates finds in a window unless `--results` says otherwise: enough to feel the speed.
const GUI_RESULTS: usize = 1_000_000;

zelazo::ir::named_enum! {
    /// Krokiet's own options; the shared ones are [`Common`]'s.
    enum Flag: "option" {
        Tool => "--tool",
        State => "--state",
        Results => "--results",
        Mock => "--mock",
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
    real: bool,
    gallery: Option<usize>,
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
            Flag::State => options.state = Some(cli::parsed(&arg, &mut args)?),
            Flag::Results => options.results = Some(cli::parsed(&arg, &mut args)?),
            Flag::ListStates => options.list_states = true,
            Flag::Mock => options.mock = true,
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
        .assets(icons::assets().or(crate::pictures::pictures()))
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
    if options.list_states {
        return Ok(State::ALL
            .iter()
            .map(|state| state.as_str())
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let size = options.common.size.unwrap_or((1100, 760));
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
        let window = WindowOptions {
            title: format!("Krokiet (zelazo) {}", crate::VERSION),
            control,
            debug_overlay,
            slow_frame: options.capture.is_some().then_some(SlowFrame {
                threshold: std::time::Duration::ZERO,
                report: crate::capture::frame,
            }),
            ..options.common.window_options()
        };
        let app = if options.mock {
            let mut app = Krokiet::mock();
            app.set_mock_results(options.results.unwrap_or(GUI_RESULTS));
            app
        } else {
            Krokiet::real_with_saved_settings()
        };
        let dark = app.settings.is_on(Switch::General(General::DarkTheme));
        let saved = (!options.mock && options.common.size.is_none())
            .then(|| crate::krokiet_config::saved_window_size(0))
            .flatten();
        let size = saved.unwrap_or(size);
        run_app(app, window, move |harness| {
            Server::new(
                harness
                    .size(size.0, size.1)
                    .theme(krokiet_zelazo_widgets::theme(dark))
                    .assets(icons::assets().or(crate::pictures::pictures())),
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
                app.scan_now();
                app
            }
            None if real => Krokiet::real(),
            None => still(tool),
        };
        harness(app, size)
    };
    match mode {
        Mode::Serve(how) => cli::serve(Server::new(start()), how).map(|()| String::new()),
        Mode::Picture(path) => cli::picture(start(), &path),
        Mode::Film(request) => cli::film_plain(start, &request),
        Mode::Explore(request) => cli::explore_shrinking(start, &request, cli::Data::Mock),
        Mode::Window { .. } => Err(CliError::Usage("choose --png FILE or one of --stdio, --mcp".to_owned())),
    }
}

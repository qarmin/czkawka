//! Repeatable performance scenarios of the phone UI: the mock with hundreds of thousands of made-up results, driven like
//! a finger would (flicks that glide, taps, the selection sheet, delete, the screens of the bottom bar) in a harness
//! without a window. Every step is timed with the stages of its frame into `steps.tsv`; `just perf` summarises it.
//! Nothing touches the disk: the mock never does.
#![expect(clippy::print_stderr, reason = "logs go to stderr, stdout stays free")]

use std::{path::PathBuf, process::ExitCode, time::Instant};

use cedinia::{
    Cedinia, Msg, Screen, SearchOption, SearchSort, SettingsTab,
    compare::Mode,
    data::Tool,
    harness, keys,
    selection::{DeselectMode, SelectMode},
};
use zelazo::test::{Harness, StepRecorder as Recorder};

const DEFAULT_RESULTS: usize = 300_000;
const PHONE: (u32, u32) = (400, 800);
const WHEEL_STEPS: usize = 100;
const WHEEL_DELTA: f32 = 160.0;
const FLICKS: usize = 20;
const FLICK_MS: u64 = 120;
const GLIDE_FRAME_MS: u64 = 16;
const GLIDE_LIMIT: usize = 120;
const TAPS: usize = 8;
const LIST_X: f32 = 200.0;
const FLICK_FROM: (f32, f32) = (200.0, 650.0);
const FLICK_TO: (f32, f32) = (200.0, 250.0);
const SLIDER_STEPS: usize = 60;
const QUERIES: [&str; 5] = ["f", "fi", "file", "file_0", "file_00"];
const SELECT_MODES: [SelectMode; 3] = [SelectMode::All, SelectMode::Invert, SelectMode::ExceptOne];
const IMAGE_TOOLS: [Tool; 2] = [Tool::SimilarImages, Tool::SimilarVideos];

const PHASES: &[(&str, &str)] = &[
    ("home_flick", "flicking the list of tool cards on the home screen"),
    ("open_tool", "opening the tool from its card"),
    ("scan_click", "pressing the scan button"),
    ("scan_wait", "the made-up scan puts its results in the list"),
    ("wheel_scroll", "turning the wheel over the list"),
    ("flick", "flicking the result list with a finger"),
    ("glide", "the list glides on after the flick, frame by frame"),
    ("scroll_to_end", "dragging the list to its end"),
    ("scroll_to_top", "dragging the list back to the top"),
    ("tap_row", "tapping rows (checks them)"),
    ("row_menu", "opening and closing the menu of a row (long press)"),
    ("select_open", "opening the selection sheet"),
    ("select_apply", "SELECTING rows (checking them)"),
    ("deselect_apply", "clearing the selection"),
    ("gallery_toggle", "switching the list to the gallery and back"),
    ("gallery_flick", "flicking the gallery"),
    ("compare_open", "opening the compare view of a group"),
    ("compare_slider", "dragging the compare slider"),
    ("compare_close", "closing the compare view"),
    ("delete_open", "opening the delete question"),
    (
        "delete_confirm",
        "DELETING the checked rows (the mock, nothing on disk)",
    ),
    ("nav", "the screens of the bottom bar"),
    ("settings_tab", "the tabs of the settings"),
    ("language_sheet", "opening the sheet of languages"),
    ("query", "typing into the File Search query"),
    ("search_option", "switching the options of File Search"),
    ("search_sort", "sorting the table of File Search"),
    ("disk_enter", "entering a folder of Disk Usage"),
    ("disk_up", "going up with the breadcrumb"),
];

fn start(results: usize) -> Harness<Cedinia> {
    let mut app = Cedinia::mock();
    app.mock_results = results;
    harness(app, PHONE)
}

fn flick(rec: &mut Recorder, h: &mut Harness<Cedinia>, phase: &str, up: bool) {
    let (from, to) = if up {
        (FLICK_FROM, FLICK_TO)
    } else {
        (FLICK_TO, FLICK_FROM)
    };
    rec.step(h, phase, |h| h.flick(from, to, FLICK_MS));
}

fn glide(rec: &mut Recorder, h: &mut Harness<Cedinia>) {
    for _ in 0..GLIDE_LIMIT {
        let before = h.frames_rendered();
        rec.advance(h, "glide", GLIDE_FRAME_MS);
        if h.frames_rendered() == before {
            break;
        }
    }
}

fn open_and_scan(rec: &mut Recorder, h: &mut Harness<Cedinia>, tool: Tool) {
    for _ in 0..FLICKS / 4 {
        flick(rec, h, "home_flick", true);
        glide(rec, h);
    }
    rec.step(h, "home_flick", |h| h.scroll(keys::HOME_LIST, 0.0, -f32::MAX / 4.0));
    rec.send(h, "open_tool", Msg::Open(tool));
    rec.click(h, "scan_click", &keys::scan(tool));
    rec.settle(h, "scan_wait");
}

fn scroll(rec: &mut Recorder, h: &mut Harness<Cedinia>, tool: Tool) {
    let list = keys::results(tool);
    for _ in 0..WHEEL_STEPS {
        rec.step(h, "wheel_scroll", |h| {
            h.scroll_at(LIST_X, 400.0, 0.0, WHEEL_DELTA).map(|_| ())
        });
    }
    for step in 0..FLICKS {
        flick(rec, h, "flick", step % 4 != 3);
        glide(rec, h);
    }
    rec.step(h, "scroll_to_end", |h| h.scroll(list.as_str(), 0.0, f32::MAX / 4.0));
    rec.step(h, "scroll_to_top", |h| h.scroll(list.as_str(), 0.0, -f32::MAX / 4.0));
}

fn taps_and_sheets(rec: &mut Recorder, h: &mut Harness<Cedinia>, tool: Tool) {
    for index in 0..TAPS {
        rec.click_if_present(h, "tap_row", &keys::result_open(tool, index));
    }
    for index in [2, 4] {
        rec.send(h, "row_menu", Msg::OpenMenu(tool, index));
        rec.send(h, "row_menu", Msg::CloseMenu);
    }
    for mode in SELECT_MODES {
        if rec.click_if_present(h, "select_open", &keys::select(tool))
            && !rec.click_if_present(h, "select_apply", &keys::select_mode(tool, mode))
        {
            rec.escape(h, "select_apply");
        }
    }
    if rec.click_if_present(h, "select_open", &keys::clear(tool))
        && !rec.click_if_present(h, "deselect_apply", &keys::deselect_mode(tool, DeselectMode::ExceptOne))
    {
        rec.escape(h, "deselect_apply");
    }
}

fn gallery_and_compare(rec: &mut Recorder, h: &mut Harness<Cedinia>, tool: Tool) {
    if !IMAGE_TOOLS.contains(&tool) {
        return;
    }
    if rec.click_if_present(h, "gallery_toggle", keys::GALLERY_TOGGLE) {
        for _ in 0..FLICKS / 2 {
            flick(rec, h, "gallery_flick", true);
            glide(rec, h);
        }
        rec.click(h, "gallery_toggle", keys::GALLERY_TOGGLE);
    }
    if rec.click_if_present(h, "compare_open", &keys::compare(tool)) {
        for mode in [Mode::Split, Mode::Overlay, Mode::Diff, Mode::Side] {
            rec.send(h, "compare_open", Msg::CompareMode(mode));
        }
        rec.send(h, "compare_open", Msg::CompareMode(Mode::Split));
        for step in 0..SLIDER_STEPS {
            rec.send(h, "compare_slider", Msg::CompareSlider((step % 100) as f64 / 100.0));
        }
        rec.send(h, "compare_close", Msg::CloseCompare);
    }
}

fn delete(rec: &mut Recorder, h: &mut Harness<Cedinia>, tool: Tool) {
    rec.send(h, "select_apply", Msg::Select(tool, SelectMode::All));
    if rec.click_if_present(h, "delete_open", &keys::delete(tool)) {
        rec.click(h, "delete_confirm", keys::DELETE_CONFIRM);
        rec.settle(h, "delete_confirm");
    }
}

fn screens(rec: &mut Recorder, h: &mut Harness<Cedinia>) {
    for key in [
        keys::NAV_DIRECTORIES,
        keys::NAV_SETTINGS,
        keys::NAV_TOOLS,
        keys::NAV_SETTINGS,
        keys::NAV_TOOLS,
    ] {
        rec.click(h, "nav", key);
    }
    rec.send(h, "nav", Msg::Show(Screen::Settings));
    for tab in [SettingsTab::Tools, SettingsTab::Info, SettingsTab::General] {
        rec.send(h, "settings_tab", Msg::SettingsTab(tab));
    }
    rec.send(h, "language_sheet", Msg::OpenLanguages(true));
    rec.send(h, "language_sheet", Msg::OpenLanguages(false));
    rec.send(h, "nav", Msg::Show(Screen::Home));
}

fn list_tool(rec: &mut Recorder, tool: Tool, results: usize) {
    let mut h = start(results);
    open_and_scan(rec, &mut h, tool);
    scroll(rec, &mut h, tool);
    taps_and_sheets(rec, &mut h, tool);
    gallery_and_compare(rec, &mut h, tool);
    screens(rec, &mut h);
    rec.send(&mut h, "open_tool", Msg::Open(tool));
    delete(rec, &mut h, tool);
}

fn file_search(rec: &mut Recorder, results: usize) {
    let tool = Tool::FileSearch;
    let mut h = start(results);
    open_and_scan(rec, &mut h, tool);
    scroll(rec, &mut h, tool);
    for query in QUERIES {
        rec.send(&mut h, "query", Msg::SearchText(query.to_owned()));
    }
    rec.send(&mut h, "query", Msg::SearchOptionsOpen(true));
    for option in SearchOption::ALL {
        rec.send(&mut h, "search_option", Msg::SearchOption(option));
    }
    for sort in SearchSort::ALL {
        rec.send(&mut h, "search_sort", Msg::SearchSort(sort));
    }
    rec.send(&mut h, "query", Msg::SearchText(String::new()));
    taps_and_sheets(rec, &mut h, tool);
    screens(rec, &mut h);
}

fn disk_usage(rec: &mut Recorder, results: usize) {
    let tool = Tool::DiskUsage;
    let mut h = start(results);
    open_and_scan(rec, &mut h, tool);
    scroll(rec, &mut h, tool);
    for level in 0..3 {
        rec.send(&mut h, "disk_enter", Msg::DiskEnter(0));
        scroll(rec, &mut h, tool);
        rec.send(&mut h, "disk_enter", Msg::DiskEnter(1 + level));
    }
    for level in (0..3).rev() {
        rec.send(&mut h, "disk_up", Msg::DiskUp(level));
    }
    screens(rec, &mut h);
}

struct Options {
    out: PathBuf,
    results: usize,
    tools: Vec<String>,
}

fn parse() -> Result<Options, String> {
    let mut options = Options {
        out: PathBuf::from("tmp/perf/manual"),
        results: DEFAULT_RESULTS,
        tools: Vec::new(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--out" => options.out = PathBuf::from(value()?),
            "--results" => options.results = value()?.parse().map_err(|error| format!("--results: {error}"))?,
            "--tool" => options.tools.push(value()?),
            other => {
                return Err(format!(
                    "unknown option {other}; takes --out DIR --results N --tool SLUG..."
                ));
            }
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match parse() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let mut rec = match Recorder::new(&options.out, PHASES) {
        Ok(rec) => rec,
        Err(error) => {
            eprintln!("{}: {error}", options.out.display());
            return ExitCode::from(2);
        }
    };
    if let Some(unknown) = options
        .tools
        .iter()
        .find(|slug| !Tool::ALL.iter().any(|tool| tool.slug() == slug.as_str()))
    {
        eprintln!(
            "no tool {unknown}; the tools are {}",
            Tool::ALL.map(Tool::slug).join(", ")
        );
        return ExitCode::from(2);
    }
    let started = Instant::now();
    for tool in Tool::ALL {
        if !options.tools.is_empty() && !options.tools.iter().any(|slug| slug == tool.slug()) {
            continue;
        }
        rec.begin_group(tool.slug(), &format!("with {} made-up results", options.results));
        match tool {
            Tool::DiskUsage => disk_usage(&mut rec, options.results),
            Tool::FileSearch => file_search(&mut rec, options.results),
            _ => list_tool(&mut rec, tool, options.results),
        }
    }
    rec.finish();
    eprintln!(
        "all scenarios in {:.1?}, {} failed steps, results in {}",
        started.elapsed(),
        rec.failures(),
        options.out.display()
    );
    ExitCode::SUCCESS
}

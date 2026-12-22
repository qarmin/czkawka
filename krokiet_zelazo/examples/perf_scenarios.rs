//! Repeatable performance scenarios: the mock with millions of made-up results, driven like a user would (a wheel
//! sweep, the pointer walking over rows, clicks, menus, popups, delete) in a harness without a window. Every step is
//! timed (the whole step with its frame, and the stages of that frame) into `steps.tsv`; `just perf` summarises it.
//! Nothing touches the disk: the mock never does.

#![expect(clippy::print_stderr, reason = "logs go to stderr, stdout stays free")]

use std::{path::PathBuf, process::ExitCode, time::Instant};

use krokiet_zelazo::{
    Krokiet, Msg, Popup, Screen,
    data::Tool,
    file_search::{FileSearchMsg, Toggle},
    harness,
    selection::SelectMode,
};
use zelazo::{
    app::{App, Key},
    test::Harness,
};

const DEFAULT_RESULTS: usize = 2_000_000;
const DEFAULT_WINDOW: (u32, u32) = (1100, 760);
const ROW_HEIGHT: f32 = 23.0;
const WHEEL_STEPS: usize = 150;
const WHEEL_DELTA: f32 = 240.0;
const HOVER_STEPS: usize = 200;
const CLICK_STEPS: usize = 25;
const SCAN_TICK_MS: u64 = 50;
const SCAN_TICK_LIMIT: usize = 400;
const LIST_POINT_X: f32 = 520.0;
const LIST_TOP: f32 = 140.0;
const LIST_BOTTOM: f32 = 700.0;
const VISIBLE_ROWS: usize = 14;
const QUERIES: [&str; 6] = ["f", "fi", "file", "file_0", "file_00", "folder_000"];
const SELECT_MODES: [SelectMode; 3] = [SelectMode::SelectAll, SelectMode::Invert, SelectMode::DeselectAll];
const SORT_MENU: [usize; 3] = [1, 2, 0];

const PHASES: &[(&str, &str)] = &[
    ("scan_click", "pressing Scan"),
    ("scan_tick", "the made-up scan runs, tick by tick"),
    ("wheel_scroll", "turning the mouse wheel over the list"),
    ("scroll_to_end", "dragging the list to its end"),
    ("scroll_to_top", "dragging the list back to the top"),
    ("scroll_to_middle", "dragging the list to its middle"),
    ("hover_rows", "moving the mouse over the rows"),
    (
        "wheel_and_hover",
        "turning the wheel and moving the mouse over the rows in turns",
    ),
    ("row_click", "clicking rows"),
    ("checkbox_click", "clicking the checkboxes of rows"),
    ("context_open", "opening the context menu of a row"),
    ("sort_apply", "SORTING the whole list"),
    ("select_apply", "SELECTING rows (checking them)"),
    ("delete_open", "opening the delete question"),
    (
        "delete_confirm",
        "DELETING the checked rows (the mock, nothing on disk)",
    ),
    ("query", "typing into the File Search query"),
];

type Recorder = zelazo::test::StepRecorder;

fn start(tool: Tool, results: usize, size: (u32, u32)) -> Harness<Krokiet> {
    let mut app = Krokiet::mock();
    app.set_mock_results(results);
    drop(app.update(Msg::Show(Screen::Tool(tool))));
    harness(app, size)
}

fn scan(rec: &mut Recorder, h: &mut Harness<Krokiet>) {
    rec.click(h, "scan_click", "scan");
    for _ in 0..SCAN_TICK_LIMIT {
        if h.app().scanning().is_none() {
            break;
        }
        rec.advance(h, "scan_tick", SCAN_TICK_MS);
    }
    rec.settle(h, "scan_settle");
}

fn list_point(step: usize, steps: usize) -> (f32, f32) {
    let fraction = step as f32 / steps as f32;
    let wobble = (step % 7) as f32 * 90.0;
    (240.0 + wobble, LIST_TOP + fraction * (LIST_BOTTOM - LIST_TOP))
}

fn scroll_and_hover(rec: &mut Recorder, h: &mut Harness<Krokiet>, list: &str) {
    for _ in 0..WHEEL_STEPS {
        rec.step(h, "wheel_scroll", |h| {
            h.scroll_at(LIST_POINT_X, 400.0, 0.0, WHEEL_DELTA).map(|_| ())
        });
    }
    rec.step(h, "scroll_to_end", |h| h.scroll(list, 0.0, f32::MAX / 4.0));
    let total = h.app().rows().len() as f32 * ROW_HEIGHT;
    rec.step(h, "scroll_to_top", |h| h.scroll(list, 0.0, -total));
    rec.step(h, "scroll_to_middle", |h| h.scroll(list, 0.0, total / 2.0));
    for step in 0..HOVER_STEPS {
        rec.step(h, "hover_rows", |h| h.hover(list_point(step, HOVER_STEPS)));
    }
    for step in 0..HOVER_STEPS / 2 {
        rec.step(h, "wheel_and_hover", |h| {
            h.scroll_at(LIST_POINT_X, 400.0, 0.0, WHEEL_DELTA / 2.0)?;
            h.hover(list_point(step, HOVER_STEPS / 2))
        });
    }
    rec.step(h, "scroll_to_top", |h| h.scroll(list, 0.0, -total));
}

fn clicks_and_menus(rec: &mut Recorder, h: &mut Harness<Krokiet>, tool: Tool) {
    let key = tool.key();
    for step in 0..CLICK_STEPS {
        rec.step(h, "row_click", |h| h.click(list_point(step, CLICK_STEPS)).map(|_| ()));
    }
    drop(h.key(Key::Escape));
    let items: Vec<usize> = (1..=VISIBLE_ROWS)
        .filter(|row| h.app().rows().get(*row).is_some_and(|data| !data.header))
        .collect();
    for row in items {
        rec.click(h, "checkbox_click", &format!("results-{key}-row-{row}-checkbox"));
    }
    for row in [2, 4, 6] {
        rec.step(h, "context_open", |h| {
            h.context_click(format!("results-{key}-row-{row}").as_str()).map(|_| ())
        });
        rec.escape(h, "context_close");
    }
    rec.send(
        h,
        "context_open_msg",
        Msg::Open(Popup::Context {
            row: 3,
            x: 300.0,
            y: 200.0,
        }),
    );
    rec.escape(h, "context_close");
}

fn chrome(rec: &mut Recorder, h: &mut Harness<Krokiet>, tool: Tool) {
    for (open, close) in [("settings", "settings-ok"), ("tool-settings", "subsettings-ok")] {
        if rec.click_if_present(h, &format!("open_{open}"), open) {
            rec.click(h, &format!("close_{open}"), close);
        }
        h.settle();
    }
    rec.click(h, "open_about", "logo");
    rec.escape(h, "close_about");
    for key in ["show-messages", "show-messages", "left-toggle", "left-toggle"] {
        rec.click(h, "panel_toggle", key);
    }
    let other = if tool == Tool::BigFiles {
        Tool::EmptyFolders
    } else {
        Tool::BigFiles
    };
    rec.click(h, "tool_switch_away", &format!("tool-{}", other.key()));
    rec.click(h, "tool_switch_back", &format!("tool-{}", tool.key()));
}

fn sort_select_delete(rec: &mut Recorder, h: &mut Harness<Krokiet>) {
    for mode in SORT_MENU {
        if rec.click_if_present(h, "sort_open", "sort") {
            rec.click(h, "sort_apply", &format!("sort-menu-{mode}"));
        }
        h.settle();
    }
    for mode in SELECT_MODES {
        rec.click(h, "select_open", "select");
        rec.escape(h, "select_close");
        rec.send(h, "select_apply", Msg::Select(mode));
    }
    rec.send(h, "select_apply", Msg::Select(SelectMode::SelectAll));
    rec.click(h, "delete_open", "delete");
    rec.click(h, "delete_confirm", "dialog-ok");
    rec.settle(h, "delete_settle");
}

fn list_tool(rec: &mut Recorder, tool: Tool, results: usize, size: (u32, u32)) {
    let mut h = start(tool, results, size);
    scan(rec, &mut h);
    let list = format!("results-{}-list", tool.key());
    scroll_and_hover(rec, &mut h, &list);
    clicks_and_menus(rec, &mut h, tool);
    chrome(rec, &mut h, tool);
    sort_select_delete(rec, &mut h);
}

fn file_search(rec: &mut Recorder, results: usize, size: (u32, u32)) {
    let tool = Tool::FileSearch;
    let mut h = start(tool, results, size);
    scan(rec, &mut h);
    let list = format!("results-{}-list", tool.key());
    scroll_and_hover(rec, &mut h, &list);
    for query in QUERIES {
        rec.send(&mut h, "query", Msg::FileSearch(FileSearchMsg::Query(query.to_owned())));
    }
    for toggle in [Toggle::Regex, Toggle::CaseSensitive, Toggle::Exact, Toggle::FullPath] {
        rec.send(&mut h, "toggle", Msg::FileSearch(FileSearchMsg::Toggle(toggle)));
    }
    rec.send(&mut h, "query", Msg::FileSearch(FileSearchMsg::Query(String::new())));
    for category in 0..4 {
        rec.click(&mut h, "category", &format!("file-search-category-{category}"));
        h.settle();
    }
    clicks_and_menus(rec, &mut h, tool);
    chrome(rec, &mut h, tool);
    sort_select_delete(rec, &mut h);
}

fn disk_usage(rec: &mut Recorder, results: usize, size: (u32, u32)) {
    let tool = Tool::DiskUsage;
    let mut h = start(tool, results, size);
    scan(rec, &mut h);
    for mode in ["disk-treemap", "disk-rings", "disk-treemap"] {
        for step in 0..HOVER_STEPS {
            let (x, y) = list_point(step, HOVER_STEPS);
            rec.step(&mut h, &format!("hover_{mode}"), |h| h.hover((x + 200.0, y)));
        }
        for step in 0..CLICK_STEPS {
            let (x, y) = list_point(step, CLICK_STEPS);
            rec.step(&mut h, &format!("click_{mode}"), |h| {
                h.click((x + 200.0, y)).map(|_| ())
            });
        }
        for step in 0..CLICK_STEPS / 5 {
            let (x, y) = list_point(step, CLICK_STEPS / 5);
            rec.step(&mut h, &format!("zoom_{mode}"), |h| {
                h.click_times((x + 200.0, y), 2).map(|_| ())
            });
            rec.escape(&mut h, "zoom_escape");
        }
        rec.click(
            &mut h,
            "mode_switch",
            if mode == "disk-treemap" {
                "disk-rings"
            } else {
                "disk-treemap"
            },
        );
    }
    for toggle in ["disk-headers", "disk-borders", "disk-headers", "disk-borders"] {
        rec.click(&mut h, "toolbar_toggle", toggle);
    }
    chrome(rec, &mut h, tool);
}

#[derive(Debug)]
struct Options {
    out: PathBuf,
    results: usize,
    tools: Vec<String>,
    size: (u32, u32),
}

fn parse() -> Result<Options, String> {
    let mut options = Options {
        out: PathBuf::from("tmp/perf/manual"),
        results: DEFAULT_RESULTS,
        tools: Vec::new(),
        size: DEFAULT_WINDOW,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--out" => options.out = PathBuf::from(value()?),
            "--results" => options.results = value()?.parse().map_err(|error| format!("--results: {error}"))?,
            "--tool" => options.tools.push(value()?),
            "--window" => {
                let text = value()?;
                let (width, height) = text.split_once('x').ok_or("--window takes WxH")?;
                options.size = (
                    width.parse().map_err(|_| "--window takes WxH")?,
                    height.parse().map_err(|_| "--window takes WxH")?,
                );
            }
            other => {
                return Err(format!(
                    "unknown option {other}; takes --out DIR --results N --tool KEY... --window WxH"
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
    let started = Instant::now();
    for tool in Tool::ALL {
        if !options.tools.is_empty() && !options.tools.contains(&tool.key()) {
            continue;
        }
        rec.begin_group(&tool.key(), &format!("with {} made-up results", options.results));
        match tool {
            Tool::DiskUsage => disk_usage(&mut rec, options.results, options.size),
            Tool::FileSearch => file_search(&mut rec, options.results, options.size),
            _ => list_tool(&mut rec, tool, options.results, options.size),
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

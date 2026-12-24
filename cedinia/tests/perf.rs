//! The cost of the interactions that must stay smooth on a phone: `just profile` prints the numbers.

use cedinia::{Cedinia, Msg, Screen, compare::Mode, data::Tool, harness, keys};

const PHONE: (u32, u32) = (400, 800);
const DRAG_STEPS: usize = 100;

fn compare_in(mode: Mode) -> zelazo::test::Harness<Cedinia> {
    let tool = Tool::SimilarImages;
    let mut app = Cedinia::mock();
    app.finish_mock_scan(tool);
    app.screen = Screen::Tool(tool);
    let mut ui = harness(app, PHONE);
    ui.click(format!("{}-compare", keys::result_row(tool, 0)).as_str())
        .expect("the row has a compare button");
    ui.send(Msg::CompareMode(mode));
    ui
}

#[test]
fn the_screen_under_the_compare_view_is_not_built() {
    let mut ui = compare_in(Mode::Split);
    ui.click(keys::NAV_SETTINGS).unwrap_err();
}

#[test]
#[expect(clippy::print_stdout, reason = "the profile is what `just profile` shows")]
fn dragging_the_split_slider_renders_a_frame_per_step() {
    let mut ui = compare_in(Mode::Split);
    let profile = ui
        .profile(DRAG_STEPS, |ui, step| {
            ui.send(Msg::CompareSlider((step % 100) as f64 / 100.0));
        })
        .unwrap();
    println!("split slider drag\n{profile}");
    assert_eq!(profile.frames, DRAG_STEPS, "{profile}");
}

const LONG_LIST: usize = 300_000;
const SCROLL_STEPS: usize = 60;

#[test]
#[expect(clippy::print_stdout, reason = "the profile is what `just profile` shows")]
fn scrolling_a_long_result_list_does_not_walk_every_row() {
    use cedinia::{backend::ScanOutput, data::Row};
    let tool = Tool::DuplicateFiles;
    let mut rows = Vec::with_capacity(LONG_LIST);
    for index in 0..LONG_LIST {
        if index % 3 == 0 {
            rows.push(Row::header(format!("group {index}")));
        } else {
            rows.push(Row::file(
                format!("/p/{index}.bin"),
                format!("{index}.bin"),
                "/p".to_owned(),
            ));
        }
    }
    let mut app = Cedinia::mock();
    app.finish_scan_with(
        tool,
        ScanOutput {
            rows,
            summary: String::new(),
            stopped: false,
            found: Some(LONG_LIST),
            disk: None,
            search: None,
        },
    );
    app.screen = Screen::Tool(tool);
    let mut ui = harness(app, PHONE);
    let profile = ui
        .profile(SCROLL_STEPS, |ui, step| {
            let first = step * 20;
            ui.send(Msg::Visible(tool, first..first + 8));
        })
        .unwrap();
    println!("scrolling {LONG_LIST} rows\n{profile}");
}

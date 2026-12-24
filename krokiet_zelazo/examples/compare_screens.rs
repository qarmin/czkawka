//! The screens of this port on clean settings, named as `krokiet/src/screenshots.rs` names them:
//! `cargo run --example compare_screens -- <output directory> <fixture directory> [dark|light]`.

#![expect(clippy::print_stderr, reason = "an example reports on stderr")]
use std::{path::Path, time::Duration};

use krokiet_zelazo::{
    Krokiet, Msg, PathEntry, Popup, Screen,
    data::Tool,
    harness,
    options::{Combo, General, Search, Switch},
};

const SIZE: (u32, u32) = (1100, 900);
/// `off:linear`, `smooth:lift30`, ...: the text raster to try instead of the theme's own.
const RASTER_ENV: &str = "COMPARE_RASTER";
/// A screen name prefix: only the screens starting with it are made.
const ONLY_ENV: &str = "COMPARE_ONLY";
const LIGHT_ARG: &str = "light";
const SETTLE_MS: u64 = 300;
const FIXED_SCAN_TIME: &str = "20ms";
const SCAN_TIMEOUT: Duration = Duration::from_secs(120);

type Window = zelazo::test::Harness<Krokiet>;

fn app(fixture: &str, home: &Path) -> Krokiet {
    krokiet_zelazo::backend::init_paths(Some((home.join("cache"), home.join("config"))));
    let mut app = Krokiet::real();
    app.included = vec![PathEntry {
        path: fixture.to_owned(),
        reference: false,
        selected: false,
    }];
    app.excluded.clear();
    app.settings.flip(Switch::Search(Search::UseCache));
    app
}

fn themed(raster: &str) -> zelazo::theme::Theme {
    use zelazo::theme::{Lift, TextCoverage, TextHinting};
    let (hinting, coverage) = raster.split_once(':').unwrap_or((raster, "fuller"));
    let mut theme = krokiet_zelazo_widgets::theme(true);
    theme.text_raster.hinting = if hinting == "off" {
        TextHinting::Off
    } else {
        TextHinting::Smooth
    };
    theme.text_raster.coverage = match coverage {
        "linear" => TextCoverage::Linear,
        "fuller" => TextCoverage::Fuller,
        lift => TextCoverage::Lifted(
            lift.strip_prefix("lift")
                .and_then(|percent| percent.parse().ok())
                .and_then(Lift::new)
                .expect("lift<1-99>"),
        ),
    };
    theme
}

fn save(window: &mut Window, out: &Path, name: &str) {
    if std::env::var(ONLY_ENV).is_ok_and(|only| !name.starts_with(&only)) {
        return;
    }
    window.advance(SETTLE_MS);
    let path = out.join(format!("{name}.png"));
    match window.save_png(&path) {
        Ok(()) => eprintln!("screenshot {name}"),
        Err(error) => eprintln!("screenshot {name} failed: {error}"),
    }
}

fn scan(window: &mut Window, tool: Tool) {
    window.send(Msg::Show(Screen::Tool(tool)));
    window.advance(SETTLE_MS);
    if window.click("scan").is_err() {
        return;
    }
    window.wait_until(SCAN_TIMEOUT, |app| app.scanning().is_none());
}

fn popup(window: &mut Window, out: &Path, name: &str, tool: Tool, popup: Popup) {
    window.send(Msg::Show(Screen::Tool(tool)));
    window.send(Msg::Open(popup));
    save(window, out, &format!("popup__{name}"));
    window.send(Msg::ClosePopup);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(out), Some(fixture)) = (args.next(), args.next()) else {
        eprintln!("usage: compare_screens <output directory> <fixture directory> [dark|light]");
        std::process::exit(2);
    };
    let light = args.next().is_some_and(|theme| theme == LIGHT_ARG);
    krokiet_zelazo::backend::fix_scan_time(FIXED_SCAN_TIME);
    let out = Path::new(&out);
    std::fs::create_dir_all(out).expect("the output directory");
    let home = out.join("..").join("zelazo_home");
    drop(std::fs::remove_dir_all(&home));
    let mut window = harness(app(&fixture, &home), SIZE);
    if let Ok(raster) = std::env::var(RASTER_ENV) {
        window = window.theme(themed(&raster));
    }
    if light {
        window.send(Msg::Switch(Switch::General(General::DarkTheme)));
    }
    window.advance(SETTLE_MS);
    for tool in Tool::ALL {
        scan(&mut window, tool);
        save(&mut window, out, &format!("tool__{}", tool.key()));
        window.send(Msg::Open(Popup::ToolSettings));
        save(&mut window, out, &format!("tool_settings__{}", tool.key()));
        window.send(Msg::ClosePopup);
    }
    popup(&mut window, out, "help", Tool::DuplicateFiles, Popup::Help);
    popup(
        &mut window,
        out,
        "new_directory",
        Tool::DuplicateFiles,
        Popup::ManualPath(true),
    );
    for (name, popup_kind) in [
        ("select", Popup::Select),
        ("sort", Popup::Sort),
        ("custom_select", Popup::CustomSelect),
        ("delete", Popup::Delete),
        ("trash", Popup::Trash),
        ("move", Popup::Move),
        ("save", Popup::Save),
        ("hardlink", Popup::Hardlink),
        ("softlink", Popup::Softlink),
    ] {
        scan(&mut window, Tool::DuplicateFiles);
        popup(&mut window, out, name, Tool::DuplicateFiles, popup_kind);
    }
    scan(&mut window, Tool::BadExtensions);
    popup(
        &mut window,
        out,
        "rename_bad_extensions",
        Tool::BadExtensions,
        Popup::Rename,
    );
    scan(&mut window, Tool::BadNames);
    popup(&mut window, out, "rename_bad_names", Tool::BadNames, Popup::Rename);
    scan(&mut window, Tool::ExifRemover);
    popup(&mut window, out, "clean_exif", Tool::ExifRemover, Popup::Clean);
    scan(&mut window, Tool::VideoOptimizer);
    popup(&mut window, out, "optimize", Tool::VideoOptimizer, Popup::Optimize);
    window.send(Msg::Choose(Combo::OptimizerMode, 0));
    popup(&mut window, out, "crop_video", Tool::VideoOptimizer, Popup::Optimize);
    scan(&mut window, Tool::DuplicateFiles);
    window.send(Msg::Open(Popup::Settings));
    save(&mut window, out, "popup__settings");
    window.send(Msg::Open(Popup::CleanCache));
    save(&mut window, out, "popup__clean_cache");
    window.send(Msg::ClosePopup);
    window.send(Msg::ClosePopup);
    scan(&mut window, Tool::DuplicateFiles);
    window.send(Msg::Open(Popup::OtherApps));
    save(&mut window, out, "popup__other_apps");
    window.send(Msg::ClosePopup);
    window.send(Msg::Show(Screen::About));
    save(&mut window, out, "screen__about");
    window.send(Msg::Show(Screen::Tool(Tool::DuplicateFiles)));
    window.send(Msg::ToggleLeftPanel);
    save(&mut window, out, "screen__left_panel_collapsed");
    for page in 0..krokiet_zelazo::GALLERY_PAGES.len() {
        window.send(Msg::GalleryPage(page));
        save(&mut window, out, &format!("screen__widget_gallery_{page}"));
    }
}

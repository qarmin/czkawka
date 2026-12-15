//! Crops of the duplicates list drawn with different text rasters, to pick the one closest to Slint's text.
use krokiet_zelazo::{Krokiet, Msg, Screen, data::Tool};
use zelazo::theme::{Lift, TextCoverage, TextHinting, TextRaster};

fn main() {
    let out = std::env::args().nth(1).expect("output directory");
    std::fs::create_dir_all(&out).expect("directory");
    let variants = [
        ("smooth_fuller", TextHinting::Smooth, TextCoverage::Fuller),
        ("off_fuller", TextHinting::Off, TextCoverage::Fuller),
        ("smooth_linear", TextHinting::Smooth, TextCoverage::Linear),
        ("off_linear", TextHinting::Off, TextCoverage::Linear),
        (
            "smooth_lift50",
            TextHinting::Smooth,
            TextCoverage::Lifted(Lift::new(50).expect("a lift")),
        ),
        (
            "off_lift50",
            TextHinting::Off,
            TextCoverage::Lifted(Lift::new(50).expect("a lift")),
        ),
    ];
    for (name, hinting, coverage) in variants {
        let mut theme = krokiet_zelazo_widgets::theme(true);
        theme.text_raster = TextRaster {
            hinting,
            coverage,
            ..TextRaster::default()
        };
        let mut window = zelazo::test::Harness::new(Krokiet::mock())
            .size(1100, 900)
            .theme(theme)
            .assets(krokiet_zelazo_widgets::icons::assets());
        window.send(Msg::Show(Screen::Tool(Tool::DuplicateFiles)));
        window.advance(300);
        window.click("scan").expect("scan");
        window.wait_until(std::time::Duration::from_secs(10), |app| app.scanning().is_none());
        window.advance(300);
        window
            .save_png(std::path::Path::new(&format!("{out}/{name}.png")))
            .expect("png");
    }
}

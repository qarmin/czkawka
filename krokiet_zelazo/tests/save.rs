//! Save writes the files of `czkawka_core` into the current folder; kept in its own test binary because the test
//! changes the current folder of the whole process.

use std::{fs, path::Path, time::Duration};

use krokiet_zelazo::{
    Krokiet, PathEntry, Screen,
    data::Tool,
    harness,
    options::{Search, Switch},
};

#[test]
fn save_after_a_real_scan_writes_the_core_result_files() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("krokiet_zelazo_save");
    drop(fs::remove_dir_all(&base));
    let scanned = base.join("scanned");
    let output = base.join("output");
    fs::create_dir_all(&scanned).unwrap();
    fs::create_dir_all(&output).unwrap();
    krokiet_zelazo::backend::init_paths(Some((base.join("cache"), base.join("config"))));
    fs::write(scanned.join("a.bin"), vec![1_u8; 32 * 1024]).unwrap();
    fs::write(scanned.join("b.bin"), vec![1_u8; 32 * 1024]).unwrap();
    std::env::set_current_dir(&output).unwrap();
    let mut app = Krokiet::real();
    app.included = vec![PathEntry {
        path: scanned.to_string_lossy().into_owned(),
        reference: false,
        selected: false,
    }];
    app.excluded.clear();
    app.settings.flip(Switch::Search(Search::UseCache));
    app.tool = Tool::DuplicateFiles;
    app.screen = Screen::Tool(Tool::DuplicateFiles);
    let mut h = harness(app, (1100, 760));
    h.click("scan").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| app.scanning().is_none()));
    h.click("save").unwrap();
    h.click("dialog-ok").unwrap();
    assert!(h.wait_until(Duration::from_secs(30), |app| {
        app.messages.iter().any(|line| line.starts_with("Saved results"))
    }));
    for name in [
        "results_duplicates.txt",
        "results_duplicates_pretty.json",
        "results_duplicates_compact.json",
    ] {
        assert!(output.join(name).exists(), "{name}: {:?}", h.app().messages);
    }
}

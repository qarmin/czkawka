use std::{
    fs,
    sync::{Arc, atomic::AtomicBool},
};

use tempfile::TempDir;

use crate::{
    common::{tool_data::CommonData, traits::Search},
    tools::temporary::{Temporary, TemporaryParameters},
};

#[test]
fn single_included_and_excluded_files_are_honoured() {
    let dir = TempDir::new().unwrap();
    let active = dir.path().join("active");
    let loose = dir.path().join("loose");
    fs::create_dir_all(&active).unwrap();
    fs::create_dir_all(&loose).unwrap();
    fs::write(active.join("robin.tmp"), "a").unwrap();
    fs::write(active.join("wren.tmp"), "a").unwrap();
    fs::write(loose.join("pine.tmp"), "a").unwrap();
    fs::write(loose.join("oak.tmp"), "a").unwrap();

    let mut tool = Temporary::new(TemporaryParameters::new());
    tool.set_included_paths(vec![active.clone(), loose.join("pine.tmp")]);
    tool.set_excluded_paths(vec![active.join("robin.tmp")]);
    tool.search(&Arc::new(AtomicBool::new(false)), None);

    let mut names: Vec<_> = tool
        .get_temporary_files()
        .iter()
        .map(|e| e.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["pine.tmp", "wren.tmp"]);
}

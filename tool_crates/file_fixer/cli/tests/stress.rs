//! `file_fixer stress make`: one damaged copy per kind of damage, named after the original and the damage.

use std::process::Command;

fn run(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_file_fixer"))
        .args(arguments)
        .output()
        .expect("the binary runs")
}

#[test]
fn make_writes_a_named_copy_per_damage_and_a_manifest() {
    let directory = tempfile::tempdir().expect("temp directory");
    let input = directory.path().join("Q.mp4");
    let data: Vec<u8> = (0..400_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    std::fs::write(&input, &data).expect("write the input");
    let out = directory.path().join("out");

    let output = run(&[
        "stress",
        "make",
        input.to_str().expect("utf-8"),
        "-o",
        out.to_str().expect("utf-8"),
    ]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    for name in [
        "Q-CUT60.mp4",
        "Q-FLIP.mp4",
        "Q-HOLE4K.mp4",
        "Q-TAILJUNK.mp4",
        "stress.json",
    ] {
        assert!(out.join(name).is_file(), "{name} is written");
    }
    let cut = std::fs::read(out.join("Q-CUT60.mp4")).expect("read");
    assert_eq!(cut.len(), data.len() * 6 / 10);
    assert_eq!(
        cut,
        data.get(..cut.len()).expect("prefix"),
        "a cut keeps the start verbatim"
    );
    let holed = std::fs::read(out.join("Q-HOLE4K.mp4")).expect("read");
    assert_eq!(holed.len(), data.len() - 4096);
}

#[test]
fn list_names_every_damage_without_writing() {
    let output = run(&["stress", "make", "unused.mp4", "-o", "unused", "--list"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(
        text.contains("CUT60") && text.contains("FLIP") && text.contains("SWAP"),
        "{text}"
    );
}

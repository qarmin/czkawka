//! Message ids of the English (fallback) translations of Cedinia as Rust constants: a misspelled id does not compile.

const FALLBACK: &str = "i18n/en/cedinia.ftl";

fn main() {
    bundle_cjk_font();
    println!("cargo::rerun-if-changed={FALLBACK}");
    println!("cargo::rerun-if-changed=build.rs");
    let source = std::fs::read_to_string(FALLBACK).expect("the Cedinia translations are part of the repository");
    let code = zelazo_i18n::rust_constants(&source).expect("the English translations parse");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(std::path::Path::new(&out).join("ids.rs"), code).expect("OUT_DIR is writable");
}

const FONT_ENV: &str = "CZKAWKA_CJK_FONT";
const FEATURE_ENV: &str = "CARGO_FEATURE_BUNDLED_CJK_FONT";
const FONT_OUT_FILE: &str = "cjk_font.ttc";

/// Copies the font of the `bundled_cjk_font` feature to `OUT_DIR`; without the path the file is empty, so builds with `--all-features` (clippy, tests) still work and the app just has no bundled font.
fn bundle_cjk_font() {
    println!("cargo::rerun-if-env-changed={FONT_ENV}");
    let data = match (std::env::var_os(FEATURE_ENV), std::env::var_os(FONT_ENV)) {
        (Some(_), Some(path)) => {
            println!("cargo::rerun-if-changed={}", std::path::Path::new(&path).display());
            std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {FONT_ENV}={}: {e}", path.to_string_lossy()))
        }
        (Some(_), None) => {
            println!("cargo::warning=bundled_cjk_font is on but {FONT_ENV} is not set, no CJK font is bundled");
            Vec::new()
        }
        _ => Vec::new(),
    };
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(std::path::Path::new(&out).join(FONT_OUT_FILE), data).expect("OUT_DIR is writable");
}

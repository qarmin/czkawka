use std::env;

fn main() {
    bundle_cjk_font();
    // UI tests find elements through debug info, which cargo test (debug profile) needs without extra env variables
    let debug_info = env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let mut config = slint_build::CompilerConfiguration::new().with_debug_info(debug_info);
    if env::var("SLINT_STYLE").is_err() || env::var("SLINT_STYLE") == Ok(String::new()) {
        config = config.with_style("fluent-dark".into());
    }
    slint_build::compile_with_config("ui/main_window.slint", config).expect("Unable to compile slint file");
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

use std::env;

fn main() {
    // UI tests find elements through debug info, which cargo test (debug profile) needs without extra env variables
    let debug_info = env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let mut config = slint_build::CompilerConfiguration::new().with_debug_info(debug_info);
    if env::var("SLINT_STYLE").is_err() || env::var("SLINT_STYLE") == Ok(String::new()) {
        config = config.with_style("fluent-dark".into());
    }
    slint_build::compile_with_config("ui/main_window.slint", config).expect("Unable to compile slint file");
}

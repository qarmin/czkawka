use zelazo::shell::WindowOptions;

/// Adds the Noto Sans CJK font compiled into the binary; without the `bundled_cjk_font` feature the options stay as they are.
#[cfg(feature = "bundled_cjk_font")]
pub fn apply(options: WindowOptions) -> WindowOptions {
    static CJK_FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cjk_font.ttc"));
    if CJK_FONT.is_empty() {
        return options;
    }
    options.font_bytes(CJK_FONT)
}

#[cfg(not(feature = "bundled_cjk_font"))]
pub const fn apply(options: WindowOptions) -> WindowOptions {
    options
}

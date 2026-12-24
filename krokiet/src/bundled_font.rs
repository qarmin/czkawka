#[cfg(feature = "bundled_cjk_font")]
mod embedded {
    use std::sync::Arc;

    use slint::fontique_012::{
        fontique::{Blob, FallbackKey, Script},
        shared_collection,
    };

    static CJK_FONT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cjk_font.ttc"));

    const LANGUAGE_ZH_TW: &str = "zh-TW";
    const LANGUAGE_JA: &str = "ja";
    const LANGUAGE_KO: &str = "ko";

    const CJK_SCRIPTS: [&[u8; 4]; 5] = [b"Hani", b"Hira", b"Kana", b"Hang", b"Bopo"];

    #[derive(Clone, Copy)]
    enum HanVariant {
        Simplified,
        Traditional,
        Japanese,
        Korean,
    }

    impl HanVariant {
        fn for_language(language: &str) -> Self {
            match language {
                LANGUAGE_ZH_TW => Self::Traditional,
                LANGUAGE_JA => Self::Japanese,
                LANGUAGE_KO => Self::Korean,
                _ => Self::Simplified,
            }
        }

        const fn family_name(self) -> &'static str {
            match self {
                Self::Simplified => "Noto Sans CJK SC",
                Self::Traditional => "Noto Sans CJK TC",
                Self::Japanese => "Noto Sans CJK JP",
                Self::Korean => "Noto Sans CJK KR",
            }
        }
    }

    pub fn register(language: &str) {
        if CJK_FONT.is_empty() {
            return;
        }
        let mut collection = shared_collection();
        let mut families: Vec<_> = collection
            .register_fonts(Blob::new(Arc::new(CJK_FONT)), None)
            .into_iter()
            .map(|(family, _)| family)
            .collect();
        let preferred = HanVariant::for_language(language).family_name();
        // The variant of the UI language goes first, because the same Han characters have different shapes per language
        families.sort_by_key(|family| collection.family_name(*family) != Some(preferred));
        for script in CJK_SCRIPTS {
            collection.append_fallbacks(
                FallbackKey::new(Script::from_bytes(*script), None),
                families.iter().copied(),
            );
        }
    }
}

/// Makes CJK text readable with no system font for it; does nothing without the `bundled_cjk_font` feature.
pub fn register(language: &str) {
    #[cfg(feature = "bundled_cjk_font")]
    embedded::register(language);
    #[cfg(not(feature = "bundled_cjk_font"))]
    let _ = language;
}

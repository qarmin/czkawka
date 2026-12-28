//! The quick presets of Similar Videos: choosing one writes its numbers into the fields the Custom sliders edit
//! (the values of Krokiet's `apply_similar_videos_visual_preset` and `apply_similar_videos_audio_preset`).

use crate::{
    data::Tool,
    options::{Combo, SubCheck, Switch, TextField},
    settings::SettingsState,
};

struct Visual {
    max_difference: u32,
    window_count: u32,
    skip: u32,
    hash_duration: u32,
    tolerance: u32,
    min_windows: f64,
    subclip: f64,
}

/// Near-identical, Similar and Movies; index 0 is Custom, which leaves the numbers alone.
const VISUAL: [Visual; 3] = [
    Visual {
        max_difference: 3,
        window_count: 8,
        skip: 15,
        hash_duration: 10,
        tolerance: 10,
        min_windows: 0.8,
        subclip: 0.7,
    },
    Visual {
        max_difference: 14,
        window_count: 5,
        skip: 15,
        hash_duration: 10,
        tolerance: 25,
        min_windows: 0.5,
        subclip: 0.4,
    },
    Visual {
        max_difference: 8,
        window_count: 8,
        skip: 90,
        hash_duration: 12,
        tolerance: 15,
        min_windows: 0.6,
        subclip: 0.5,
    },
];

struct Audio {
    similarity: u32,
    length_ratio: f64,
    min_duration: u32,
    max_difference: u32,
}

/// Identical videos, Clip in longer video and Similar content.
const AUDIO: [Audio; 3] = [
    Audio {
        similarity: 90,
        length_ratio: 0.85,
        min_duration: 5,
        max_difference: 2,
    },
    Audio {
        similarity: 80,
        length_ratio: 0.05,
        min_duration: 10,
        max_difference: 3,
    },
    Audio {
        similarity: 25,
        length_ratio: 0.4,
        min_duration: 10,
        max_difference: 6,
    },
];

impl SettingsState {
    /// Writes the numbers of the preset just chosen in `combo`; other combos and Custom change nothing.
    pub fn apply_video_preset(&mut self, combo: Combo, index: usize) {
        let Some(preset) = index.checked_sub(1) else {
            return;
        };
        let mut set = |field: TextField, value: String| drop(self.texts.insert(field, value));
        match combo {
            Combo::VideoPreset => {
                let Some(visual) = VISUAL.get(preset) else {
                    return;
                };
                set(TextField::VideoMaxDifference, visual.max_difference.to_string());
                set(TextField::VideoWindowCount, visual.window_count.to_string());
                set(TextField::VideoSkip, visual.skip.to_string());
                set(TextField::VideoHashDuration, visual.hash_duration.to_string());
                set(TextField::VideoDurationTolerance, visual.tolerance.to_string());
                set(TextField::VideoMinMatchingWindows, visual.min_windows.to_string());
                set(TextField::VideoSubclipMinMatch, visual.subclip.to_string());
                self.switches
                    .insert(Switch::Sub(Tool::SimilarVideos, SubCheck::CropDetect));
            }
            Combo::AudioPreset => {
                let Some(audio) = AUDIO.get(preset) else {
                    return;
                };
                set(TextField::AudioSimilarityPercent, audio.similarity.to_string());
                set(TextField::AudioLengthRatio, audio.length_ratio.to_string());
                set(TextField::AudioMinDuration, audio.min_duration.to_string());
                set(TextField::AudioMaxDifference, audio.max_difference.to_string());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_preset_fills_the_fields_and_custom_leaves_them() {
        let mut state = SettingsState::default();
        state.apply_video_preset(Combo::VideoPreset, 0);
        assert_eq!(state.text(TextField::VideoWindowCount), "5");
        state.apply_video_preset(Combo::VideoPreset, 1);
        assert_eq!(state.text(TextField::VideoWindowCount), "8");
        assert_eq!(state.text(TextField::VideoMinMatchingWindows), "0.8");
        state.apply_video_preset(Combo::AudioPreset, 3);
        assert_eq!(state.text(TextField::AudioSimilarityPercent), "25");
        assert_eq!(state.text(TextField::AudioMaxDifference), "6");
    }
}

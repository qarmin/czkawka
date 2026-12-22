//! What a repair does to a file, in terms a user can read, derived from the strategy that won.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RepairAction {
    /// The header or signature is missing or wrong and is written again.
    FixHeader,
    /// Sizes stored in the header do not match the data and are corrected.
    FixSizes,
    /// The file lacks its ending (an end marker, a trailer) and gets one.
    AddEnding,
    /// The damaged end of the file is cut off.
    CutDamagedEnd,
    /// The `moov` box of an MP4 (the index of its pictures and sound) is rebuilt.
    RebuildMoov,
    /// The index, directory or cross-reference table of the container is rebuilt.
    RebuildIndex,
    /// The streams are copied into a fresh container.
    Remux,
    /// Damaged parts are skipped or dropped and the rest is kept.
    SkipDamage,
    /// The raw video stream is carved out of the file and packed again.
    CarveStream,
    /// A repair the list above has no word for.
    Other,
}

impl RepairAction {
    pub const ALL: [Self; 10] = [
        Self::FixHeader,
        Self::FixSizes,
        Self::AddEnding,
        Self::CutDamagedEnd,
        Self::RebuildMoov,
        Self::RebuildIndex,
        Self::Remux,
        Self::SkipDamage,
        Self::CarveStream,
        Self::Other,
    ];

    /// The action of the strategy with this name (the names are listed in `file_fixer::formats`).
    pub fn from_strategy(strategy: &str) -> Self {
        match strategy {
            "bmp_fix_header"
            | "bmp_rebuild_header"
            | "jpeg_rebuild_header"
            | "flac_rebuild_header"
            | "png_restore_signature"
            | "png_rebuild_header"
            | "avi_rebuild_header"
            | "gif_rebuild_header"
            | "mkv_rebuild_header"
            | "pdf_rebuild_header"
            | "tiff_rebuild_header"
            | "webp_rebuild_header"
            | "wav_rebuild_header" => Self::FixHeader,
            "webp_fix_size" | "wav_fix_sizes" => Self::FixSizes,
            "jpeg_append_eoi" | "gif_add_trailer" => Self::AddEnding,
            "bmp_truncate"
            | "flac_truncate"
            | "png_truncate"
            | "gif_truncate"
            | "mkv_truncate_to_cluster"
            | "mpeg_truncate_to_packet"
            | "pdf_truncate"
            | "tiff_truncate"
            | "webp_truncate"
            | "wav_truncate"
            | "jpeg_crop"
            | "jpeg_crop_unverified"
            | "mp4_fragment_cut"
            | "gif_keep_partial_frame" => Self::CutDamagedEnd,
            "mp4_rebuild_index" | "mp4_relink" => Self::RebuildMoov,
            "pdf_rebuild_xref"
            | "pdf_rebuild_catalog"
            | "zip_rebuild_directory"
            | "tiff_rewrite_directory"
            | "tiff_directory_from_reference" => Self::RebuildIndex,
            "png_ignore_crc"
            | "png_decode_past_damage"
            | "zip_drop_broken_members"
            | "zip_salvage_partial_member"
            | "avi_vidia"
            | "mkv_vidia"
            | "mpeg_vidia"
            | "mp4_vidia"
            | "flac_resync" => Self::SkipDamage,
            "mp4_carve_mjpeg" | "mp4_carve_mpeg4" | "mp4_carve_h263" => Self::CarveStream,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RepairAction;

    #[test]
    fn strategies_map_to_what_they_do() {
        assert_eq!(
            RepairAction::from_strategy("mp4_rebuild_index"),
            RepairAction::RebuildMoov
        );
        assert_eq!(RepairAction::from_strategy("jpeg_append_eoi"), RepairAction::AddEnding);
        assert_eq!(RepairAction::from_strategy("png_truncate"), RepairAction::CutDamagedEnd);
        assert_eq!(
            RepairAction::from_strategy("zip_rebuild_directory"),
            RepairAction::RebuildIndex
        );
        assert_eq!(RepairAction::from_strategy("something_new"), RepairAction::Other);
    }

    #[test]
    fn every_known_strategy_has_a_specific_action() {
        let sources = [
            include_str!("formats/bmp.rs"),
            include_str!("formats/avi.rs"),
            include_str!("formats/avi_rebuild.rs"),
            include_str!("formats/jpeg.rs"),
            include_str!("formats/jpeg_rebuild.rs"),
            include_str!("formats/flac.rs"),
            include_str!("formats/gif.rs"),
            include_str!("formats/mkv.rs"),
            include_str!("formats/mpeg.rs"),
            include_str!("formats/pdf.rs"),
            include_str!("formats/png.rs"),
            include_str!("formats/png_rebuild.rs"),
            include_str!("formats/tiff.rs"),
            include_str!("formats/wav.rs"),
            include_str!("formats/webp.rs"),
            include_str!("formats/zip.rs"),
            include_str!("formats/mp4.rs"),
            include_str!("formats/mp4_rebuild.rs"),
            include_str!("formats/mp4_relink.rs"),
            include_str!("formats/mp4_fragments.rs"),
            include_str!("formats/mp4_elementary.rs"),
        ];
        let mut names = 0;
        for source in sources {
            let mut lines = source.lines();
            while let Some(line) = lines.next() {
                if !line.contains("fn name(&self)") {
                    continue;
                }
                let Some(body) = lines.next() else { break };
                let name = body.trim().trim_matches('"');
                if name.ends_with("_verbatim") {
                    continue;
                }
                names += 1;
                assert_ne!(RepairAction::from_strategy(name), RepairAction::Other, "{name}");
            }
        }
        assert!(names > 40, "found only {names} strategies");
    }
}

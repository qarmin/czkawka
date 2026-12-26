# TODO

## Verify

- Krokiet parallel scans: code compiles and is only unit-tested by `cargo test`; run several tools at once in the GUI and check progress per tab, stopping one tab, the finished-tab highlight, summary and info text restored on tab switch, CPU and disk contention with big scans, settings changes during a scan, the Clean button of the cache popup disabled while a scan or action runs, cache saved through a `.tmp` file and rename

- Bundled CJK font (`bundled_cjk_font`): Krokiet and Cedinia compile with it but were not run with it, and the Android build was not compiled at all. The zelazo `font_bytes` API has no per language Han variant order, so Japanese and Chinese may share shapes.
- Krokiet scan scope sets and presets: checked by hand in the GUI under Xvfb only (delete preset, new set, delete set warning, scope window with overrides); not checked: Duplicate and Rename of a set, folders text editing with `ref:`, Save as new set, Set as default changing tools that follow it, CLI folders (the `Imported` set), loading a preset file written before the sets existed, light theme, the narrow window
- Krokiet help text for scan scope and presets was written, not reviewed in the Help window

## File Search

- Verify: krokiet and cedinia File Search screens have been compiled and unit tested, but not checked visually (layout, long press selection on a touch device, context menu position).
- Verify: File Search on a scan of millions of entries (memory, filter and sort latency, selection of everything); compare with `cargo bench -p czkawka_core --bench file_search_benchmark`.
- CLI: a `file-search` subcommand (`--query`, `--regex`, `--category`) on top of `Filter`.
- Filter: glob mode (`*.jpg`) next to plain text and regex.
- Krokiet File Search: the Type column of the list is still text (it shows the category name), while the toggles above are icons; decide together with the list redesign.

## Removing ffmpeg, Symphonia, rodio

- `audia` and `vidia` are path dependencies (`../../audia`, `../../vidia`) of `czkawka_core`; they have to become versioned dependencies before a release.
- Video optimizer: hardware encoders still run the `ffmpeg` binary (`video_converter.rs`, `ffmpeg_utils.rs`, `build_runtime_info.rs`); move detection and encoding to `vidia` when it supports them, then remove ffmpeg completely.
- Video optimizer: the quality number is the old CRF value read as an H.264 quantiser (`quality_from_crf`); `vidia` maps it to the same quality for every codec, so the defaults 23 and 30 and the slider range 0-51 may need rechecking per codec.
- Video optimizer: `verify` of `vidia` is switched on only together with overwriting the original; decide whether it should be a setting.
- `same_music` tags still use lofty: see `audia/docs/TODO.md`.
- Rename `CheckedTypes::VIDEO_FFPROBE` and `VIDEO_FFMPEG` (they now mean the structure check and the full decoding check), with the CLI parser, Krokiet settings and the cache keys.
- Verify: Krokiet and the CLI texts and instructions still say that `ffmpeg` is needed for broken videos, similar videos and thumbnails; update `instructions/` and the `core_ffmpeg_*` messages.
- Verify: caches `cache_same_music_fingerprints_audia_*`, `cache_similar_videos_audio_audia_*` and `cache_similar_videos_*__vidia` start empty after the switch; the old files are not deleted.
- Verify: default `maximum_difference` of same music and similar videos audio was calibrated for rusty-chromaprint; on `test_resources/audio` the medium similarity (0.5) now also groups `base_low_quality.mp3`.
- Krokiet: the "scan finished" sound was removed together with rodio (`audio_player.rs` is a stub, the settings entry is always disabled); it needs a pure Rust decoder (audia) and an output library, and the `audio_feature` settings, translations and `KROKIET_AUDIO_STOP_FILE` text should be removed or restored.
- `krokiet_zelazo` still uses the Symphonia fork (own workspace).

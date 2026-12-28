# External dependencies

Bugs, gaps and pitfalls in external dependencies, each with the place of its workaround in Czkawka. Only what is current is listed: an entry that is fixed upstream or no longer applies is deleted. Nothing is reported upstream without asking the owner.

audia, vidia and imagia are git dependencies on qarmin/rust-multimedia (checked against fff2d4a). The status is empty while the entry is still to report, and `reported - <link>` (or a short note) once there is more to say.

## To report

Report at: https://github.com/qarmin/rust-multimedia/issues

### vidia 0.1.0

| What | Where in czkawka (workaround) | Status |
|---|---|---|
| Hardware encoding exists (feature `encode-hardware`, `TranscodeOptions::hardware`) but is not used: the old `HardwareEncoder` choice (NVENC, VAAPI, QSV, VideoToolbox, AMF) was removed together with the ffmpeg command line, so the video optimizer is software only now. Reconnecting it needs the feature, a `Choice` in `VideoTranscodeFixParams` and the GUI/CLI option | `czkawka_core/src/tools/video_optimizer/core/video_transcoder.rs` (`transcode_params_to_options`) | czkawka side, to decide |
| The README says hardware encoding was "not tried on a device yet" and `docs/COMPARISONS.md` says only Intel was tried (VA-API, Media Foundation). NVENC, AMD (VA-API and Media Foundation), VideoToolbox are untested, so wiring it into czkawka without tests on those cards is risky | - | needs tests on real hardware |
| `Backend` has no QSV and no AMF: Intel and AMD are reached through VA-API (Linux) or Media Foundation (Windows, encoding only), so the old five-value choice cannot be mapped 1:1; a user-facing choice has to be `Backend` (auto, vaapi, nvidia, mediafoundation, videotoolbox) plus an optional device name | - | design question |
| Hardware encoders: no VP9, AV1 only 8 bits and one tile, no pictures predicted from later ones (larger files for the same quality), HEVC 8 and 10 bits, H.264 8 bits. The codec list of the optimizer (H.264, H.265, AV1, VP9) is therefore only partly accelerated | - | known, `vidia/docs/TODO.md` |
| A driver may crash the whole process; `hardware::guard::set_state_dir` has to be called at the start of the program for the next start to avoid it. Czkawka (core, CLI, Krokiet) would have to give a cache directory for it | - | needed before hardware is used |
| `transcode` with decoder and encoder on the same card copies every picture through memory (12 MB for 4K), so hardware transcoding of large videos is slower than it could be | - | known, `vidia/docs/TODO.md` |
| Noise reduction is only the own filter (`NoiseFilter`, strength 1.0 to 10.0 as about the standard deviation of the noise). There is no `hqdn3d`-like choice of luma/chroma spatial and temporal strengths that the old option offered; czkawka maps its strength 1-10 straight to it and keeps the name `NoiseReductionMethod::Hqdn3d` (label "hqdn3d (fast)") for compatibility with saved settings | `video_transcoder.rs` (`noise_reduction`), `encoding.rs` (`NoiseReductionMethod`) | czkawka side: rename the method and the label; vidia: nothing missing unless more methods are wanted |
| `Quality::of_qp` takes the old CRF number as an H.264 quantiser; the defaults 23 (optimizer) and 30 and the slider 0-51 were chosen for x264/x265/SVT-AV1 CRF and give different sizes per codec | `czkawka_core/src/tools/video_optimizer/encoding.rs` (`quality_from_crf`) | to measure per codec |
| Sound is not decoded (`COMPARISONS.md`: "packets are found and copied, those of AAC, AC-3 and FLAC checked"), so Broken Files "Video (full decode)" checks the picture and the container but not the whole sound track as `ffmpeg -v error` did | `czkawka_core/src/tools/broken_files/core.rs` (`check_broken_video_with_vidia`, `Depth::Full`) | known gap |
| A file with a codec or container vidia does not know is `Verdict::Unsupported` and is reported as fine by Broken Files, so some real damage in rare formats that ffmpeg would catch is silent; only a file that is not recognised at all is reported | `core.rs` (`check_broken_video_with_vidia`) | known gap |
| Transcoding writes only MP4 or Matroska; sources in AVI, FLV, MPEG-TS, WMV and others become one of these, with some tracks lost (`Transcoding::lost_tracks`), but the optimizer writes `*.czkawka_optimized.mp4` and with overwrite renames it over the original path, so an `.avi` name can hold an MP4 | `video_converter.rs` (`process_video`) | czkawka side, check |
| Encoders are 1.1 to 3 times slower than ffmpeg on one core (AV1 slowest) and `Speed` is not exposed by the optimizer, so the default speed is used | `video_transcoder.rs` (`TranscodeOptions::speed`) | czkawka side: add a setting, vidia: speed |
| `verify` (decode the new file before replacing the old one) is switched on only together with overwriting the original | `video_transcoder.rs` | czkawka side, to decide |

### audia 0.1.0

| What | Where in czkawka (workaround) | Status |
|---|---|---|
| Tags of Same Music are still read with lofty, as audia has no complete tag reading for every format czkawka handled | `czkawka_core/src/tools/same_music/` | see `audia/docs/TODO.md` |
| The default `maximum_difference` of Same Music and of Similar Videos audio was calibrated for rusty-chromaprint; on `test_resources/audio` the medium similarity (0.5) now also groups `base_low_quality.mp3`, so the presets may need recalibration | `czkawka_core/src/common/audio_fingerprint.rs` | to measure |

## Pitfalls (not bugs)

### rust-multimedia (audia, vidia, imagia)

| What | Where in czkawka (workaround) | Status |
|---|---|---|
| `vidia` depends on `imagia` by a path inside the repository, so `vidia::Image` and `imagia::Image` are different types as soon as `imagia` comes from crates.io, and `image_hasher` (feature `unstable_imagia`) implements its trait only for the crates.io one | `[patch.crates-io] imagia = { git = ... }` in the root `Cargo.toml` | pitfall until vidia and imagia are released together |
| `audia` and `vidia` are not on crates.io yet, so they are git dependencies; a release of czkawka needs versioned ones | `czkawka_core/Cargo.toml` | pitfall |
| New caches (`cache_same_music_fingerprints_audia_*`, `cache_similar_videos_audio_audia_*`, `cache_similar_videos_*__vidia`) start empty after the switch, and the old cache files are not deleted | `czkawka_core/src/tools/same_music/`, `similar_videos/` | pitfall |

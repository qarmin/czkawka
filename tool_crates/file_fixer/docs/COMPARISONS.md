# Comparisons

Versions are the newest stable release at the time of writing. "us" is file_fixer 0.1.0. Only repair is compared: what each tool can do with a file that is damaged (truncated, index lost, header destroyed), not what it does with healthy files.

### ffmpeg 8.0.1 (`-c copy` remux, with `-err_detect ignore_err`)

| Feature | us | ffmpeg |
|---|---|---|
| MP4 without `moov` (interrupted recording) | yes, trim, index rebuild, profile cache of the camera | no, "moov atom not found" |
| Fragmented MP4 cut at the last whole fragment | yes | yes, reads what is there |
| AVI with a destroyed RIFF header and index | yes, container rebuilt around the chunk chain | partial, the demuxer can rebuild a missing index, not a destroyed header |
| MKV/WebM truncated | yes, byte-faithful cut at the last cluster | yes, remux fixes lengths and cues, but rewrites the file |
| WAV with wrong length fields | yes | yes |
| FLAC with damaged frames | yes, CRC check, resynchronization, byte-faithful | partial, skips bad frames, no CRC report |
| Images (PNG, JPEG, GIF, BMP, TIFF, WebP) | yes, format specific strategies, byte-faithful where possible | partial, decodes what it can and re-encodes, JPEG loses quality |
| PDF, ZIP | yes | no |
| Several candidate repairs scored against each other | yes | no |
| Explicit outcome (healthy, partial, unsupported, unrecoverable) in the exit code | yes | no |

### untrunc (anthwlock fork, rolling `latest` release)

| Feature | us | untrunc |
|---|---|---|
| MP4, MOV, M4V, 3GP without index | yes, MOV, M4V, 3GP and HEIC through the MP4 strategies | yes |
| Needs a healthy reference file | partial, optional, a profile of the camera is remembered by `scan-profiles` | yes, always |
| Camera specific recovery (GoPro, Sony XAVC, Canon HEVC) | no | yes |
| Stretching video to match audio duration | no | yes |
| Other containers (AVI, MKV, MPEG-PS) | yes | no |
| Images, audio, documents | yes | no |

### qpdf 12.4.3

| Feature | us | qpdf |
|---|---|---|
| Cross-reference table rebuilt from the objects | yes | yes, automatic when the table is broken |
| Objects inside compressed object streams | yes | yes |
| Truncation to the last complete object | yes | partial, reconstructs what it can and warns |
| Header and catalog reconstruction | yes | partial |
| Content repair, linearization, encryption, page operations | no | yes |

### flac 1.5.0

| Feature | us | flac |
|---|---|---|
| Per-frame CRC verification | yes | yes, `flac -t` |
| Truncation to the verified prefix, resynchronization past damage | yes, writes a repaired FLAC file | partial, `-F` continues decoding after errors, writes WAV, not FLAC |
| Header rebuilt from the frames | yes | no |

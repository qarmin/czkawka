use std::io::{self, BufRead};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct ScanStream {
    pub(super) report: Vec<u8>,
    pub(super) diagnostics: Vec<u8>,
    pub(super) started: bool,
}

pub(super) fn read_terminal(mut reader: impl BufRead, roots: usize, progress: impl Fn(String)) -> io::Result<ScanStream> {
    let mut stream = ScanStream::default();
    reader.read_until(0, &mut stream.diagnostics)?;
    if stream.diagnostics.last() != Some(&0) {
        return Ok(stream);
    }
    stream.diagnostics.pop();
    let mut header = Vec::new();
    reader.read_until(0, &mut header)?;
    let translate_newlines = match header.as_slice() {
        b"KROKIET-ROOTS\r\n\0" => true,
        b"KROKIET-ROOTS\n\0" => false,
        _ => {
            stream.diagnostics.extend(header);
            reader.read_to_end(&mut stream.diagnostics)?;
            return Ok(stream);
        }
    };
    stream.started = true;
    for _ in 0..roots {
        let mut root = Vec::new();
        reader.read_until(0, &mut root)?;
        if root.last() != Some(&0) {
            stream.diagnostics.extend(root);
            return Ok(stream);
        }
        if translate_newlines {
            restore_newlines(&mut root);
        }
        stream.report.extend(root);
    }
    if read_frames(&mut reader, &mut stream.diagnostics, progress)? {
        reader.read_until(0, &mut stream.report)?;
        if stream.report.last() == Some(&0) {
            stream.report.pop();
        } else {
            stream.report.clear();
        }
        reader.read_to_end(&mut stream.diagnostics)?;
    }
    Ok(stream)
}

fn restore_newlines(bytes: &mut Vec<u8>) {
    let mut original = bytes.iter().copied().peekable();
    let mut restored = Vec::with_capacity(bytes.len());
    while let Some(byte) = original.next() {
        if byte != b'\r' || original.peek() != Some(&b'\n') {
            restored.push(byte);
        }
    }
    *bytes = restored;
}

fn read_frames(mut reader: impl BufRead, diagnostics: &mut Vec<u8>, progress: impl Fn(String)) -> io::Result<bool> {
    let mut frame = Vec::new();
    let mut last_update = None;
    loop {
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() {
            publish_frame(&frame, diagnostics, &mut last_update, &progress);
            return Ok(false);
        }
        let mut consumed = 0;
        for part in bytes.split_inclusive(|byte| matches!(byte, b'\r' | b'\n' | 0)) {
            consumed += part.len();
            match part.split_last() {
                Some((delimiter @ (b'\r' | b'\n' | 0), text)) => {
                    frame.extend(text);
                    publish_frame(&frame, diagnostics, &mut last_update, &progress);
                    frame.clear();
                    if *delimiter == 0 {
                        reader.consume(consumed);
                        return Ok(true);
                    }
                }
                _ => frame.extend(part),
            }
        }
        reader.consume(consumed);
    }
}

fn publish_frame(frame: &[u8], diagnostics: &mut Vec<u8>, last_update: &mut Option<Instant>, progress: &impl Fn(String)) {
    let clean = strip_terminal_codes(frame);
    let line = String::from_utf8_lossy(&clean);
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    if let Some(label) = progress_label(line) {
        if !label.is_empty() && last_update.is_none_or(|last| last.elapsed() >= Duration::from_millis(100)) {
            progress(label.chars().filter(|ch| !matches!(ch, '\u{2066}'..='\u{2069}' | '\u{fffd}')).collect());
            *last_update = Some(Instant::now());
        }
    } else {
        diagnostics.extend_from_slice(line.as_bytes());
        diagnostics.push(b'\n');
    }
}

fn progress_label(line: &str) -> Option<&str> {
    if let Some((label, bar)) = line.strip_suffix(']').and_then(|line| line.rsplit_once('['))
        && !bar.is_empty()
        && bar.bytes().all(|byte| matches!(byte, b'=' | b'>' | b' '))
    {
        return Some(if label.trim().is_empty() { "" } else { line });
    }
    let spinner = |symbol: char| matches!(symbol, '▹' | '▸' | '▪' | '⠁'..='⣿');
    line.chars().last().filter(|symbol| spinner(*symbol)).map(|_| line.trim_end_matches(spinner).trim_end())
}

fn strip_terminal_codes(bytes: &[u8]) -> Vec<u8> {
    let mut clean = Vec::with_capacity(bytes.len());
    let mut iter = bytes.iter().copied();
    while let Some(byte) = iter.next() {
        match byte {
            0x1b => match iter.next() {
                Some(b'[') => {
                    iter.by_ref().find(|byte| (0x40..=0x7e).contains(byte));
                }
                Some(b']') => {
                    while let Some(byte) = iter.next() {
                        if byte == 7 || (byte == 0x1b && iter.next() == Some(b'\\')) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            0..=31 | 127 => {}
            _ => clean.push(byte),
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::BufReader;

    use super::*;

    #[test]
    fn streams_ansi_progress_and_preserves_json_even_across_small_reads() {
        let log = "banner\r\n\0KROKIET-ROOTS\r\n\0/share/with\r\nnewline\0\x1b[?25l\r [           ] \r\x1b[2KAnalyzed partial hash of \u{2068}1018/1239\u{2069} files (7.96 MiB / 9.68 MiB) [====>  ]  \r\x1b[?25h\r\nwarning\r\n\0{}\0";
        let seen = RefCell::new(Vec::new());
        let output = read_terminal(BufReader::with_capacity(7, log.as_bytes()), 1, |line| seen.borrow_mut().push(line)).unwrap();
        assert_eq!(seen.into_inner(), ["Analyzed partial hash of 1018/1239 files (7.96 MiB / 9.68 MiB) [====>  ]"]);
        assert_eq!(output.report, b"/share/with\nnewline\0{}");
        assert_eq!(output.diagnostics, b"banner\r\nwarning\n");
    }

    #[test]
    fn hides_spinner_glyphs_and_isolates_without_removing_translated_text() {
        let log = "\0KROKIET-ROOTS\n\0/share\0▸▹▹▹▹\r正在扫描 \u{2068}100599\u{2069} 个文件 ▸▹▹▹▹   \r\0{}\0";
        let seen = RefCell::new(Vec::new());
        read_terminal(log.as_bytes(), 1, |line| seen.borrow_mut().push(line)).unwrap();
        assert_eq!(seen.into_inner(), ["正在扫描 100599 个文件"]);
    }

    #[test]
    fn keeps_diagnostics_when_remote_command_exits_before_the_roots() {
        let log = b"\0KROKIET-ROOTS\n\0missing path\n";
        let output = read_terminal(log.as_slice(), 1, |_| {}).unwrap();
        assert!(output.started);
        assert_eq!(output.diagnostics, b"missing path\n");
    }
}

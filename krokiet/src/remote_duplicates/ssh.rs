use std::io::{self, BufReader, Write};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::RemoteError;
use super::progress::{ScanStream, read_terminal};

const SCAN_SCRIPT: &str = include_str!("scan.sh");

pub(super) fn quote(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', "'\\''"))
}

fn shell_command(arguments: &[&str]) -> String {
    arguments.iter().map(|argument| quote(argument)).collect::<Vec<_>>().join(" ")
}

pub(super) fn ssh(host: &str, arguments: &[&str]) -> Command {
    ssh_with_terminal(host, arguments, false)
}

fn ssh_with_terminal(host: &str, arguments: &[&str], terminal: bool) -> Command {
    let mut command = Command::new("ssh");
    command.args([
        if terminal { "-tt" } else { "-T" },
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=5",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=2",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ClearAllForwardings=yes",
        "--",
        host,
    ]);
    command.arg(shell_command(arguments));
    command
}

fn checked_output(command: &mut Command) -> Result<Output, RemoteError> {
    check_status(command.output()?)
}

fn check_status(output: Output) -> Result<Output, RemoteError> {
    if output.status.success() {
        return Ok(output);
    }
    let diagnostics = String::from_utf8_lossy(&output.stderr);
    Err(RemoteError::Command(format!("{}\n{}", output.status, diagnostics.trim())))
}

pub(super) fn check_connection(host: &str) -> Result<(), RemoteError> {
    checked_output(&mut ssh(host, &["true"])).map(|_| ())
}

pub(super) fn scan(host: &str, roots: &[String], arguments: &[String], stop: &AtomicBool, progress: &(impl Fn(String) + Sync)) -> Result<Output, RemoteError> {
    let root_count = roots.len().to_string();
    let mut command = vec!["sh", "-c", SCAN_SCRIPT, "krokiet", "terminal", &root_count];
    command.extend(roots.iter().map(String::as_str));
    command.extend(arguments.iter().map(String::as_str));
    let (output, started) = run_scan(&mut ssh_with_terminal(host, &command, true), Some(roots.len()), stop, progress)?;
    if !started && pty_denied(&output) && !stop.load(Ordering::Relaxed) {
        progress(crate::flk!("rust_remote_progress_unavailable"));
        command[4] = "plain";
        let (output, _) = run_scan(&mut ssh(host, &command), None, stop, progress)?;
        return check_status(output);
    }
    check_status(output)
}

fn pty_denied(output: &Output) -> bool {
    !output.status.success()
        && String::from_utf8_lossy(&output.stderr)
            .lines()
            .any(|line| line.starts_with("PTY allocation request failed") || line.trim() == "KROKIET_PTY_UNAVAILABLE")
}

fn run_scan(command: &mut Command, root_count: Option<usize>, stop: &AtomicBool, progress: &(impl Fn(String) + Sync)) -> Result<(Output, bool), RemoteError> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take().ok_or_else(|| io::Error::other("Missing SSH stdout pipe"))?;
    let mut stderr = child.stderr.take().ok_or_else(|| io::Error::other("Missing SSH stderr pipe"))?;

    thread::scope(|scope| {
        let stdout = scope.spawn(move || {
            if let Some(roots) = root_count {
                read_terminal(BufReader::new(stdout), roots, progress)
            } else {
                Ok(ScanStream {
                    report: read_output(&mut stdout)?,
                    ..ScanStream::default()
                })
            }
        });
        let stderr = scope.spawn(move || read_output(&mut stderr));
        let mut cancelled_at = None;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if stop.load(Ordering::Relaxed) && cancelled_at.is_none() {
                if let Some(mut input) = stdin.take()
                    && let Err(err) = input.write_all(b"cancel\n")
                {
                    log::debug!("Failed to signal SSH scan: {err}");
                }
                cancelled_at = Some(Instant::now());
            }
            if cancelled_at.is_some_and(|start| start.elapsed() >= Duration::from_secs(2)) {
                if let Err(err) = child.kill() {
                    log::debug!("Failed to stop SSH process: {err}");
                }
                break child.wait()?;
            }
            thread::sleep(Duration::from_millis(50));
        };
        let ScanStream { report, mut diagnostics, started } = stdout.join().expect("SSH stdout reader thread panicked")?;
        let ssh_errors = stderr.join().expect("SSH stderr reader thread panicked")?;
        if !diagnostics.is_empty() && !ssh_errors.is_empty() {
            diagnostics.push(b'\n');
        }
        diagnostics.extend(ssh_errors);
        if stop.load(Ordering::Relaxed) {
            return Err(RemoteError::Cancelled);
        }
        Ok((
            Output {
                status,
                stdout: report,
                stderr: diagnostics,
            },
            started,
        ))
    })
}

fn read_output(reader: &mut impl io::Read) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    Ok(output)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn shell_preserves_argument_boundaries() {
        let path = "/share/O'Brien/\n $(printf unsafe) \"file\"";
        let result = Command::new("sh").args(["-c", &shell_command(&["printf", "%s", path])]).output().unwrap();
        assert_eq!(result.stdout, path.as_bytes());
    }

    #[test]
    fn falls_back_only_for_a_terminal_allocation_error() {
        let denied = Command::new("sh")
            .args(["-c", "printf '%s\\n' 'PTY allocation request failed on channel 0' >&2; exit 255"])
            .output()
            .unwrap();
        let unrelated = Command::new("sh").args(["-c", "printf '%s\\n' 'Permission denied' >&2; exit 255"]).output().unwrap();
        assert!(pty_denied(&denied));
        assert!(!pty_denied(&unrelated));
    }
}

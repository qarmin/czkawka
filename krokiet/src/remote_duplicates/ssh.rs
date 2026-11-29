use std::io::{self, Write};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::RemoteError;

const SCAN_SCRIPT: &str = include_str!("scan.sh");

fn quote(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', "'\\''"))
}

fn shell_command(arguments: &[&str]) -> String {
    arguments.iter().map(|argument| quote(argument)).collect::<Vec<_>>().join(" ")
}

fn ssh(host: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new("ssh");
    command.args([
        "-T",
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

pub(super) fn scan(host: &str, roots: &[String], arguments: &[String], stop: &AtomicBool) -> Result<Output, RemoteError> {
    let root_count = roots.len().to_string();
    let mut command = vec!["sh", "-c", SCAN_SCRIPT, "krokiet", &root_count];
    command.extend(roots.iter().map(String::as_str));
    command.extend(arguments.iter().map(String::as_str));
    run_scan(&mut ssh(host, &command), stop)
}

fn run_scan(command: &mut Command, stop: &AtomicBool) -> Result<Output, RemoteError> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take().ok_or_else(|| io::Error::other("Missing SSH stdout pipe"))?;
    let mut stderr = child.stderr.take().ok_or_else(|| io::Error::other("Missing SSH stderr pipe"))?;

    thread::scope(|scope| {
        let stdout = scope.spawn(move || read_output(&mut stdout));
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
        let stdout = stdout.join().expect("SSH stdout reader thread panicked")?;
        let stderr = stderr.join().expect("SSH stderr reader thread panicked")?;
        if stop.load(Ordering::Relaxed) {
            return Err(RemoteError::Cancelled);
        }
        check_status(Output { status, stdout, stderr })
    })
}

fn read_output(reader: &mut impl io::Read) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    reader.read_to_end(&mut output)?;
    Ok(output)
}

pub(super) fn remove_file(host: &str, path: &str) -> Result<(), RemoteError> {
    checked_output(&mut ssh(host, &["rm", "--", path])).map(|_| ())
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
}

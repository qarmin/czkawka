use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

use super::ScanReport;
use super::ssh::{quote, ssh};
use crate::flk;

impl ScanReport {
    pub(crate) fn remove_files(&self, local_paths: &[PathBuf]) -> Vec<Result<(), String>> {
        let mapped: Vec<_> = local_paths.iter().map(|path| self.paths.get(path).and_then(|remote| remote.to_str())).collect();
        let remote_paths: Vec<_> = mapped.iter().flatten().copied().collect();
        let mut outcomes = remove_files(&self.config.host, &remote_paths).into_iter();
        mapped
            .into_iter()
            .zip(local_paths)
            .map(|(remote, local)| {
                if remote.is_some()
                    && let Some(outcome) = outcomes.next()
                {
                    return outcome;
                }
                Err(flk!("rust_remote_delete_path_missing", path = local.display().to_string()))
            })
            .collect()
    }
}

fn remove_files(host: &str, paths: &[&str]) -> Vec<Result<(), String>> {
    if paths.is_empty() {
        return Vec::new();
    }
    match send_commands(&mut ssh(host, &["sh", "-s"]), paths) {
        Ok((output, write_error)) => decode_results(paths, &output, write_error.as_ref()),
        Err(err) => paths.iter().map(|path| Err(format!("{path}: {err}"))).collect(),
    }
}

fn send_commands(command: &mut Command, paths: &[&str]) -> io::Result<(Output, Option<io::Error>)> {
    let mut script = String::new();
    for path in paths {
        script.push_str("if rm -- ");
        script.push_str(&quote(path));
        script.push_str(" 2>&1; then printf '\\000%s\\000' 0; else printf '\\000%s\\000' 1; fi\n");
    }
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let mut stdin = child.stdin.take().expect("Deletion command was configured with piped stdin");
    thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(script.as_bytes()));
        let output = child.wait_with_output();
        let write_error = writer.join().expect("Deletion command writer panicked").err();
        Ok((output?, write_error))
    })
}

fn decode_results(paths: &[&str], output: &Output, write_error: Option<&io::Error>) -> Vec<Result<(), String>> {
    let mut records = output.stdout.split_inclusive(|byte| *byte == 0).map(|part| part.strip_suffix(&[0]));
    let mut missing_result = None;
    paths
        .iter()
        .map(|path| {
            // A complete pair confirms the outcome even if SSH disconnects later in the batch.
            match (records.next().flatten(), records.next().flatten()) {
                (Some(_), Some(b"0")) => Ok(()),
                (Some(reason), Some(b"1")) => Err(format!("{path}: {}", String::from_utf8_lossy(reason).trim_end())),
                _ => {
                    let reason = missing_result.get_or_insert_with(|| {
                        if let Some(err) = write_error {
                            return err.to_string();
                        }
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        format!("SSH did not confirm the deletion ({}). {}", output.status, stderr.trim()).trim_end().to_string()
                    });
                    Err(format!("{path}: {reason}"))
                }
            }
        })
        .collect()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn keeps_confirmed_results_when_ssh_disconnects_mid_batch() {
        use std::os::unix::process::ExitStatusExt;
        let output = Output {
            status: std::process::ExitStatus::from_raw(255 << 8),
            stdout: b"\x000\x00Permission denied\n\x001\x00\x000".to_vec(),
            stderr: b"Connection lost".to_vec(),
        };
        let paths = ["/share/ok", "/share/denied", "/share/unknown"];
        let results = decode_results(&paths, &output, None);
        assert_eq!(results[0], Ok(()));
        assert_eq!(results[1], Err("/share/denied: Permission denied".to_string()));
        assert!(results[2].as_ref().unwrap_err().contains("Connection lost"));
    }

    #[test]
    fn sends_paths_and_reports_missing_files_with_a_real_shell() {
        let temp = Command::new("mktemp").args(["-d"]).output().unwrap();
        assert!(temp.status.success());
        let temp = String::from_utf8(temp.stdout).unwrap();
        let directory = std::path::Path::new(temp.trim_end());
        let existing = directory.join("a 'quoted'\nfile");
        let missing = directory.join("missing");
        std::fs::write(&existing, "").unwrap();
        let paths = [missing.to_str().unwrap(), existing.to_str().unwrap()];
        let (output, write_error) = send_commands(Command::new("sh").arg("-s"), &paths).unwrap();
        assert_eq!(std::fs::read_dir(directory).unwrap().count(), 0);
        std::fs::remove_dir(directory).unwrap();
        assert!(write_error.is_none());
        let results = decode_results(&paths, &output, None);
        assert!(results[0].is_err());
        assert_eq!(results[1], Ok(()));
    }
}

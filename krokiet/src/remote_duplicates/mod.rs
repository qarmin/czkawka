mod actions;
mod report;
mod ssh;

use std::fmt;
use std::path::{Component, Path, PathBuf};

use czkawka_core::common::model::{CheckingMethod, HashType};
use serde::{Deserialize, Serialize};
use slint::ComponentHandle;

pub(crate) use self::actions::{confirm_delete, deletion_report};
pub(crate) use self::report::{DuplicateGroups, ScanReport};
use crate::connect_scan::ScanData;
use crate::{Callabler, GuiState, MainWindow, Settings, flk};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RemoteSettings {
    pub host: String,
    pub local_prefix: PathBuf,
    pub remote_prefix: String,
}

#[derive(Debug)]
pub(crate) enum RemoteError {
    MissingHost,
    InvalidMapping,
    InvalidPath(PathBuf),
    UnmappedPath(PathBuf),
    InvalidMethod,
    InvalidResponse,
    Command(String),
    Io(std::io::Error),
    Json(serde_json::Error),
    Cancelled,
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingHost => f.write_str("Enter an SSH host or alias in Remote settings."),
            Self::InvalidMapping => f.write_str("Enter absolute local and remote directory prefixes in Remote settings."),
            Self::InvalidPath(path) => write!(f, "Invalid or duplicate path: {}", path.display()),
            Self::UnmappedPath(path) => write!(f, "Path is outside the configured directories: {}", path.display()),
            Self::InvalidMethod => f.write_str("Unsupported duplicate checking method."),
            Self::InvalidResponse => f.write_str("Missing or invalid paths in the SSH response."),
            Self::Command(reason) => f.write_str(reason),
            Self::Io(err) => write!(f, "SSH process: {err}"),
            Self::Json(err) => write!(f, "Invalid czkawka duplicate JSON: {err}"),
            Self::Cancelled => f.write_str("Remote scan cancelled."),
        }
    }
}

impl std::error::Error for RemoteError {}

impl From<std::io::Error> for RemoteError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<serde_json::Error> for RemoteError {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

impl RemoteSettings {
    pub(crate) fn from_gui(settings: &Settings) -> Self {
        Self {
            host: settings.get_remote_host().trim().to_string(),
            local_prefix: PathBuf::from(settings.get_remote_local_prefix().as_str()),
            remote_prefix: settings.get_remote_path_prefix().to_string(),
        }
    }

    pub(crate) fn apply(&self, settings: &Settings) {
        settings.set_remote_host(self.host.as_str().into());
        settings.set_remote_local_prefix(self.local_prefix.to_string_lossy().as_ref().into());
        settings.set_remote_path_prefix(self.remote_prefix.as_str().into());
    }

    fn validate_host(&self) -> Result<(), RemoteError> {
        if self.host.is_empty() || self.host.starts_with('-') || self.host.chars().any(char::is_whitespace) {
            return Err(RemoteError::MissingHost);
        }
        Ok(())
    }

    fn validate_mapping(&self) -> Result<(), RemoteError> {
        if !self.local_prefix.is_absolute() || self.local_prefix.components().any(|part| matches!(part, Component::ParentDir)) || !is_absolute_remote_path(&self.remote_prefix) {
            return Err(RemoteError::InvalidMapping);
        }
        Ok(())
    }

    fn remote_path(&self, local: &Path) -> Result<String, RemoteError> {
        let relative = local.strip_prefix(&self.local_prefix).map_err(|_| RemoteError::UnmappedPath(local.into()))?;
        let mut remote = self.remote_prefix.trim_end_matches('/').to_owned();
        for part in relative.components() {
            let Component::Normal(name) = part else {
                return Err(RemoteError::InvalidPath(local.into()));
            };
            let name = name.to_str().ok_or_else(|| RemoteError::InvalidPath(local.into()))?;
            remote.push('/');
            remote.push_str(name);
        }
        if remote.is_empty() {
            remote.push('/');
        }
        Ok(remote)
    }
}

fn is_absolute_remote_path(path: &str) -> bool {
    path.starts_with('/') && !path.contains('\0') && !path.split('/').any(|part| matches!(part, "." | ".."))
}

pub(crate) fn connect_toggle(app: &MainWindow) {
    let weak = app.as_weak();
    app.global::<Callabler>().on_set_remote_mode(move |enabled| {
        let app = weak.upgrade().expect("Krokiet window must be live when toggling remote mode");
        let gui = app.global::<GuiState>();
        gui.set_remote_mode(false);
        if !enabled {
            return;
        }
        let config = RemoteSettings::from_gui(&app.global::<Settings>());
        let weak = app.as_weak();
        gui.set_remote_check_pending(true);
        std::thread::spawn(move || {
            let result = config.validate_host().and_then(|()| ssh::check_connection(&config.host));
            if let Err(err) = weak.upgrade_in_event_loop(move |app| {
                let gui = app.global::<GuiState>();
                gui.set_remote_check_pending(false);
                if config != RemoteSettings::from_gui(&app.global::<Settings>()) {
                    return;
                }
                match result {
                    Ok(()) => gui.set_remote_mode(true),
                    Err(err) => app.invoke_show_error_popup(flk!("rust_remote_ssh_not_configured", reason = err.to_string()).into()),
                }
            }) {
                log::debug!("Krokiet window closed during SSH verification: {err}");
            }
        });
    });
}

pub(crate) fn scan(data: &ScanData) -> Result<(DuplicateGroups, ScanReport, String), RemoteError> {
    let config = &data.basic_settings.remote;
    config.validate_host()?;
    config.validate_mapping()?;
    let settings = &data.custom_settings;
    let method = data.combo_box_items.duplicates_check_method.value;
    let ordinary_roots = settings.included_paths.iter().filter(|path| !settings.included_paths_referenced.contains(path));
    let roots = ordinary_roots.chain(&settings.included_paths_referenced).collect::<Vec<_>>();
    let remote_roots = roots.iter().map(|path| config.remote_path(path)).collect::<Result<Vec<_>, _>>()?;
    let args = scan_arguments(data, &remote_roots)?;
    let output = ssh::scan(&config.host, &remote_roots, &args, &data.stop_flag)?;
    let mut sections = output.stdout.splitn(roots.len() + 1, |byte| *byte == 0);
    let mut substitutions = Vec::with_capacity(roots.len());
    for local in roots {
        let remote = sections
            .next()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .filter(|path| is_absolute_remote_path(path));
        substitutions.push((PathBuf::from(remote.ok_or(RemoteError::InvalidResponse)?), local.clone()));
    }
    substitutions.sort_by_key(|(remote, _)| std::cmp::Reverse(remote.components().count()));
    let json = sections.next().ok_or(RemoteError::InvalidResponse)?.to_vec();
    let has_references = !settings.included_paths_referenced.is_empty();
    let mut groups = report::parse_groups(&json, method, has_references)?;
    let paths = report::map_groups(&mut groups, &substitutions)?;
    let report = ScanReport {
        config: config.clone(),
        paths,
        has_references,
        json,
        method,
    };
    Ok((groups, report, String::from_utf8_lossy(&output.stderr).trim().to_owned()))
}

fn scan_arguments(data: &ScanData, remote_roots: &[String]) -> Result<Vec<String>, RemoteError> {
    let config = &data.basic_settings.remote;
    let settings = &data.custom_settings;
    let method = match data.combo_box_items.duplicates_check_method.value {
        CheckingMethod::Name => "NAME",
        CheckingMethod::Size => "SIZE",
        CheckingMethod::SizeName => "SIZE_NAME",
        CheckingMethod::Hash => "HASH",
        _ => return Err(RemoteError::InvalidMethod),
    };
    let hash = match data.combo_box_items.duplicates_hash_type.value {
        HashType::Blake3 => "BLAKE3",
        HashType::Crc32 => "CRC32",
        HashType::Xxh3 => "XXH3",
    };
    let mut args = vec![
        format!("-T={}", settings.thread_number),
        format!("-s={method}"),
        format!("-t={hash}"),
        format!("-m={}", (settings.minimum_file_size as u64 * 1024).max(1)),
        format!("-i={}", settings.maximum_file_size as u64 * 1024),
        format!("-c={}", settings.duplicate_minimal_hash_cache_size.max(1)),
        format!("-Z={}", settings.duplicate_minimal_prehash_cache_size.max(1)),
    ];
    let reference_offset = remote_roots.len() - settings.included_paths_referenced.len();
    for (index, path) in remote_roots.iter().enumerate() {
        let flag = if index < reference_offset { "-d" } else { "-r" };
        args.push(format!("{flag}={path}"));
    }
    for path in &settings.excluded_paths {
        if path.starts_with(&config.local_prefix) {
            args.push(format!("-e={}", config.remote_path(path)?));
        } else if config.local_prefix.starts_with(path) {
            args.push(format!("-e={}", config.remote_prefix));
        }
    }
    append_filters(&mut args, "-E", &settings.excluded_items);
    append_filters(&mut args, "-x", &settings.allowed_extensions);
    append_filters(&mut args, "-P", &settings.excluded_extensions);
    for (enabled, arg) in [
        (!settings.recursive_search, "-R"),
        (!settings.use_cache, "-H"),
        (!settings.hide_hard_links, "-L"),
        (settings.ignore_other_file_systems, "-X"),
        (settings.duplicate_use_prehash, "-u"),
        (settings.duplicates_sub_name_case_sensitive, "-l"),
    ] {
        if enabled {
            args.push(arg.to_string());
        }
    }
    Ok(args)
}

fn append_filters(args: &mut Vec<String>, flag: &str, values: &str) {
    args.extend(values.split(',').map(str::trim).filter(|value| !value.is_empty()).map(|value| format!("{flag}={value}")));
}

impl ScanReport {
    fn matches_settings(&self, settings: &Settings) -> bool {
        self.config == RemoteSettings::from_gui(settings)
    }

    pub(crate) fn remove_file(&self, path: &Path) -> Result<(), String> {
        let remote = self
            .paths
            .get(path)
            .and_then(|path| path.to_str())
            .ok_or_else(|| flk!("rust_remote_delete_path_missing", path = path.display().to_string()))?;
        ssh::remove_file(&self.config.host, remote).map_err(|err| format!("{remote}: {err}"))
    }
}

pub(crate) fn retain_unprocessed_groups(items: &[crate::SingleMainListModel]) -> Vec<crate::SingleMainListModel> {
    items
        .chunk_by(|_, next| !next.header_row)
        .filter(|group| {
            let minimum = if group.first().is_some_and(|header| header.filled_header_row) { 2 } else { 3 };
            group.len() >= minimum || group.iter().any(|item| item.checked)
        })
        .flatten()
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_selected_file_when_other_files_in_its_group_were_removed() {
        let header = crate::SingleMainListModel {
            header_row: true,
            ..Default::default()
        };
        let single_file = crate::SingleMainListModel::default();
        let failed_file = crate::SingleMainListModel {
            checked: true,
            ..Default::default()
        };
        let result = retain_unprocessed_groups(&[header.clone(), single_file, header, failed_file]);
        assert_eq!(result.len(), 2);
        assert!(result[0].header_row);
        assert!(result[1].checked);
    }
}

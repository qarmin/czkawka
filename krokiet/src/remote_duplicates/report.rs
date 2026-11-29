use std::collections::{BTreeMap, HashMap};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use czkawka_core::common::model::CheckingMethod;
use czkawka_core::tools::duplicate::DuplicateEntry;

use super::RemoteError;

pub(crate) type DuplicateGroups = Vec<(Option<DuplicateEntry>, Vec<DuplicateEntry>)>;

pub(crate) struct ScanReport {
    pub(super) config: super::RemoteSettings,
    pub(super) paths: HashMap<PathBuf, PathBuf>,
    pub(crate) has_references: bool,
    pub(super) json: Vec<u8>,
    pub(super) method: CheckingMethod,
}

impl ScanReport {
    pub(crate) fn save(&self, directory: &Path) -> io::Result<()> {
        let groups = parse_groups(&self.json, self.method, self.has_references).map_err(io::Error::other)?;
        std::fs::write(directory.join("results_duplicates_compact.json"), &self.json)?;
        let mut pretty = io::BufWriter::new(std::fs::File::create(directory.join("results_duplicates_pretty.json"))?);
        serde_json::to_writer_pretty(&mut pretty, &serde_json::from_slice::<serde_json::Value>(&self.json)?)?;
        pretty.flush()?;
        let mut text = io::BufWriter::new(std::fs::File::create(directory.join("results_duplicates.txt"))?);
        for (reference, entries) in groups {
            for entry in reference.iter().chain(&entries) {
                writeln!(text, "{}", entry.path.display())?;
            }
            writeln!(text)?;
        }
        text.flush()
    }
}

pub(super) fn parse_groups(json: &[u8], method: CheckingMethod, has_references: bool) -> Result<DuplicateGroups, RemoteError> {
    type Files = Vec<DuplicateEntry>;
    type ReferenceGroup = (DuplicateEntry, Files);
    let groups = if has_references {
        let groups: Vec<ReferenceGroup> = match method {
            CheckingMethod::Hash => serde_json::from_slice::<BTreeMap<u64, Vec<ReferenceGroup>>>(json)?.into_values().flatten().collect(),
            CheckingMethod::Name => serde_json::from_slice::<BTreeMap<String, ReferenceGroup>>(json)?.into_values().collect(),
            CheckingMethod::Size => serde_json::from_slice::<BTreeMap<u64, ReferenceGroup>>(json)?.into_values().collect(),
            CheckingMethod::SizeName => serde_json::from_slice(json)?,
            _ => return Err(RemoteError::InvalidMethod),
        };
        groups.into_iter().map(|(reference, files)| (Some(reference), files)).collect()
    } else {
        let groups: Vec<Files> = match method {
            CheckingMethod::Hash => serde_json::from_slice::<BTreeMap<u64, Vec<Files>>>(json)?.into_values().flatten().collect(),
            CheckingMethod::Name => serde_json::from_slice::<BTreeMap<String, Files>>(json)?.into_values().collect(),
            CheckingMethod::Size => serde_json::from_slice::<BTreeMap<u64, Files>>(json)?.into_values().collect(),
            CheckingMethod::SizeName => serde_json::from_slice(json)?,
            _ => return Err(RemoteError::InvalidMethod),
        };
        groups.into_iter().map(|files| (None, files)).collect()
    };
    Ok(groups)
}

fn local_path(path: &Path, roots: &[(PathBuf, PathBuf)]) -> Result<PathBuf, RemoteError> {
    let remote = path.to_str().ok_or_else(|| RemoteError::InvalidPath(path.into()))?;
    if !super::is_absolute_remote_path(remote) {
        return Err(RemoteError::InvalidPath(path.into()));
    }
    for (remote_root, local_root) in roots {
        if let Ok(relative) = path.strip_prefix(remote_root) {
            if !relative.components().all(|part| matches!(part, Component::Normal(_))) {
                return Err(RemoteError::InvalidPath(path.into()));
            }
            return Ok(local_root.join(relative));
        }
    }
    Err(RemoteError::UnmappedPath(path.into()))
}

pub(super) fn map_groups(groups: &mut DuplicateGroups, roots: &[(PathBuf, PathBuf)]) -> Result<HashMap<PathBuf, PathBuf>, RemoteError> {
    let mut paths = HashMap::new();
    for (reference, entries) in groups {
        if let Some(reference) = reference {
            reference.path = local_path(&reference.path, roots)?;
        }
        for entry in entries {
            let local = local_path(&entry.path, roots)?;
            let remote = std::mem::replace(&mut entry.path, local.clone());
            if paths.insert(local.clone(), remote).is_some() {
                return Err(RemoteError::InvalidPath(local));
            }
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_groups_keep_same_size_but_different_hashes_separate() {
        let entry = |name| serde_json::json!({"path": name, "modified_date": 3, "size": 4, "hash": "abcd"});
        let json = serde_json::json!({"4": [[entry("/share/a"), entry("/share/b")], [entry("/share/c"), entry("/share/d")]]});
        let groups = parse_groups(&serde_json::to_vec(&json).unwrap(), CheckingMethod::Hash, false).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[1].1[0].path, Path::new("/share/c"));
    }

    #[test]
    fn parses_cli_report_shapes_for_all_checking_methods() {
        let first = serde_json::json!({"path": "/share/a", "modified_date": 3, "size": 4, "hash": ""});
        let second = serde_json::json!({"path": "/share/b", "modified_date": 3, "size": 4, "hash": ""});
        let normal = serde_json::json!([first, second]);
        let reference = serde_json::json!([first, [second]]);
        for (method, unreferenced, referenced) in [
            (CheckingMethod::Hash, serde_json::json!({"4": [normal]}), serde_json::json!({"4": [reference]})),
            (CheckingMethod::Name, serde_json::json!({"a": normal}), serde_json::json!({"a": reference})),
            (CheckingMethod::Size, serde_json::json!({"4": normal}), serde_json::json!({"4": reference})),
            (CheckingMethod::SizeName, serde_json::json!([normal]), serde_json::json!([reference])),
        ] {
            let groups = parse_groups(&serde_json::to_vec(&unreferenced).unwrap(), method, false).unwrap();
            assert_eq!(groups.len(), 1);
            assert!(groups[0].0.is_none());
            assert_eq!(groups[0].1.len(), 2);
            let groups = parse_groups(&serde_json::to_vec(&referenced).unwrap(), method, true).unwrap();
            assert_eq!(groups.len(), 1);
            assert_eq!(groups[0].0.as_ref().unwrap().path, Path::new("/share/a"));
            assert_eq!(groups[0].1[0].path, Path::new("/share/b"));
        }
    }

    #[test]
    fn rejects_components_outside_the_scan_root() {
        let roots = [(PathBuf::from("/share/photo"), PathBuf::from("/Volumes/photo"))];
        local_path(Path::new("/share/photos/other"), &roots).unwrap_err();
        local_path(Path::new("/share/photo/../other"), &roots).unwrap_err();
    }

    #[test]
    fn maps_canonical_nas_paths_and_excludes_reference_from_deletion() {
        let remote = PathBuf::from("/share/CACHEDEV_DATA/media");
        let local = PathBuf::from("/Volumes/media");
        let entry = |name| DuplicateEntry {
            path: remote.join(name),
            ..DuplicateEntry::default()
        };
        let mut groups = vec![(Some(entry("reference")), vec![entry("copy")])];
        let paths = map_groups(&mut groups, &[(remote.clone(), local.clone())]).unwrap();
        assert_eq!(groups[0].1[0].path, local.join("copy"));
        assert_eq!(paths, HashMap::from([(local.join("copy"), remote.join("copy"))]));
    }
}

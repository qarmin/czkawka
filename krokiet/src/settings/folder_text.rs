use std::path::PathBuf;

use crate::settings::scope_model::FolderScope;

const REFERENCED_PREFIX: &str = "ref: ";

pub fn format_included(folders: &FolderScope) -> String {
    folders
        .included
        .iter()
        .map(|path| {
            let prefix = if folders.referenced.contains(path) {
                REFERENCED_PREFIX
            } else {
                ""
            };
            format!("{prefix}{}", path.display())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn format_excluded(folders: &FolderScope) -> String {
    folders
        .excluded
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty())
}

pub fn parse(included_text: &str, excluded_text: &str) -> FolderScope {
    let mut included = Vec::new();
    let mut referenced = Vec::new();
    for line in lines(included_text) {
        let (is_referenced, path) = line
            .strip_prefix(REFERENCED_PREFIX.trim_end())
            .map_or((false, line), |rest| (true, rest.trim_start()));
        if path.is_empty() {
            continue;
        }
        let path = PathBuf::from(path);
        if is_referenced {
            referenced.push(path.clone());
        }
        included.push(path);
    }
    FolderScope {
        included,
        referenced,
        excluded: lines(excluded_text).map(PathBuf::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_with_referenced_paths() {
        let folders = FolderScope {
            included: vec![PathBuf::from("/a"), PathBuf::from("/b")],
            referenced: vec![PathBuf::from("/b")],
            excluded: vec![PathBuf::from("/proc")],
        };
        let parsed = parse(&format_included(&folders), &format_excluded(&folders));
        assert_eq!(parsed, folders);
    }

    #[test]
    fn blank_lines_and_spaces_are_ignored() {
        let parsed = parse("  /a  \n\n ref:   /b\nref:\n", "\n/x\n");
        assert_eq!(parsed.included, vec![PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(parsed.referenced, vec![PathBuf::from("/b")]);
        assert_eq!(parsed.excluded, vec![PathBuf::from("/x")]);
    }
}

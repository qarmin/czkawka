use std::{
    fs, mem,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use crossbeam_channel::Sender;
use log::debug;
use rayon::prelude::*;

use crate::{
    common::{
        dir_traversal::{DirTraversalBuilder, DirTraversalResult},
        model::{ToolType, WorkContinueStatus},
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common},
        scope_timer::ScopeTimer,
        tool_data::CommonToolData,
    },
    tools::bad_names::{BadNameEntry, BadNames, BadNamesParameters, Info, NameFixerParams, NameIssues},
};

impl BadNames {
    pub fn new(params: BadNamesParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::BadNames),
            information: Info::default(),
            files_to_check: Default::default(),
            bad_names_files: Default::default(),
            params,
        }
    }

    pub(crate) fn check_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("check_files");
        let result = DirTraversalBuilder::new()
            .group_by(|_fe| ())
            .stop_flag(stop_flag)
            .progress_sender(progress_sender)
            .common_data(&self.common_data)
            .build()
            .run();

        match result {
            DirTraversalResult::SuccessFiles {
                grouped_file_entries,
                warnings,
            } => {
                self.files_to_check = grouped_file_entries.into_values().flatten().collect();
                self.common_data.text_messages.warnings.extend(warnings);
                debug!("check_files - Found {} files to check.", self.files_to_check.len());

                WorkContinueStatus::Continue
            }
            DirTraversalResult::Stopped => WorkContinueStatus::Stop,
        }
    }

    pub(crate) fn look_for_bad_names_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("look_for_bad_names_files");
        if self.files_to_check.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::BadNamesChecking,
            self.files_to_check.len(),
            self.files_to_check.iter().map(|item| item.size).sum::<u64>(),
        );

        let files_to_check = std::mem::take(&mut self.files_to_check);
        let checked_issues = self.params.checked_issues.clone();

        debug!("look_for_bad_names_files - started checking for bad names");
        let bad_names_files: Vec<BadNameEntry> = files_to_check
            .into_par_iter()
            .filter_map(|file_entry| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }

                let size = file_entry.size;
                let result =
                    check_and_generate_new_name(&file_entry.path, &checked_issues).map(|new_name| BadNameEntry {
                        path: file_entry.path,
                        modified_date: file_entry.modified_date,
                        size: file_entry.size,
                        new_name,
                    });

                progress_handler.increase_items(1);
                progress_handler.increase_size(size);

                result
            })
            .collect();

        debug!("look_for_bad_names_files - ended checking for bad names");
        progress_handler.join_thread();

        self.bad_names_files = bad_names_files;
        self.information.number_of_files_with_bad_names = self.bad_names_files.len();
        debug!(
            "Found {} files with bad names.",
            self.information.number_of_files_with_bad_names
        );

        if check_if_stop_received(stop_flag) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        }
    }

    pub fn fix_bad_names(&mut self, _fix_params: NameFixerParams, stop_flag: &Arc<AtomicBool>) {
        let _timer = ScopeTimer::debug("fix_bad_names");
        // Keep the entries, so the printed results show the planned renames
        if self.common_data.dry_run {
            return;
        }

        let warnings: Vec<_> = mem::take(&mut self.bad_names_files)
            .into_par_iter()
            .map(|entry| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }

                let new_path = entry.path.with_file_name(&entry.new_name);

                if new_path.exists() {
                    return Some(Some(format!(
                        "Cannot rename {:?} to {:?}: target file already exists",
                        entry.path, new_path
                    )));
                }

                match fs::rename(&entry.path, &new_path) {
                    Ok(()) => Some(None),
                    Err(e) => Some(Some(format!(
                        "Failed to rename {:?} to {:?}: {}",
                        entry.path, new_path, e
                    ))),
                }
            })
            .while_some()
            .flatten()
            .collect();

        self.common_data.text_messages.warnings.extend(warnings);
    }
}

// Check file name against NameIssues and generate a new fixed name if issues are found.
// Re-runs until a fixed point because stripping or transliterating characters can change the
// dot layout (e.g. `photo.JPG.⋆` -> `photo.JPG` -> `photo.jpg` or `photo．JPG` -> `photo.jpg`).
pub fn check_and_generate_new_name(path: &Path, checked_issues: &NameIssues) -> Option<String> {
    let original = path.file_name()?.to_string_lossy();
    let mut current = check_and_generate_new_name_once(path, checked_issues)?;

    for _ in 0..4 {
        match check_and_generate_new_name_once(Path::new(&current), checked_issues) {
            Some(next) => current = next,
            None => break,
        }
    }

    if current == original.as_ref() as &str {
        None
    } else {
        Some(current)
    }
}

fn check_and_generate_new_name_once(path: &Path, checked_issues: &NameIssues) -> Option<String> {
    let file_name = path.file_name()?.to_string_lossy();
    let mut stem = path.file_stem()?.to_string_lossy().to_string();
    let mut extension = path.extension().map(|e| e.to_string_lossy().to_string());

    if checked_issues.uppercase_extension
        && let Some(ref mut ext) = extension
        && ext.chars().any(char::is_uppercase)
    {
        *ext = ext.to_lowercase();
    }

    if checked_issues.emoji_used {
        stem = stem.chars().filter(|c| !is_emoji(*c)).collect();

        if let Some(ref mut ext) = extension {
            *ext = ext.chars().filter(|c| !is_emoji(*c)).collect();
        }
    }

    if checked_issues.non_ascii_graphical {
        stem = sanitize_non_ascii_graphical(&stem);

        if let Some(ref mut ext) = extension {
            *ext = sanitize_non_ascii_graphical(ext);
        }
    }

    if let Some(allowed_chars) = &checked_issues.restricted_charset_allowed {
        stem = sanitize_restricted_charset(&stem, allowed_chars);

        if let Some(ref mut ext) = extension {
            *ext = sanitize_restricted_charset(ext, allowed_chars);
        }
    }

    if checked_issues.remove_duplicated_non_alphanumeric {
        stem = remove_duplicated_non_alphanumeric(&stem);

        if let Some(ref mut ext) = extension {
            *ext = remove_duplicated_non_alphanumeric(ext);
        }
    }

    if checked_issues.space_at_start_or_end {
        stem = stem.trim().to_string();

        if let Some(ref mut ext) = extension {
            *ext = ext.trim().to_string();
        }
    }

    // An empty stem would make `with_file_name` resolve to the parent directory, so fall back to a placeholder.
    if stem.trim().is_empty() {
        stem = "empty".to_string();
    }

    let new_name = if let Some(ext) = extension {
        if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
    } else {
        stem
    };

    if new_name == file_name.as_ref() as &str {
        return None;
    }

    let new_name = ensure_valid_generated_name(new_name);

    if new_name == file_name.as_ref() as &str {
        None
    } else {
        Some(new_name)
    }
}

fn is_alphanumeric(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn sanitize_non_ascii_graphical(s: &str) -> String {
    deunicode::deunicode_with_tofu_cow(s, "")
        .chars()
        .filter(|c| (c.is_ascii_graphic() && !is_illegal_filename_char(*c) && !is_shell_glob_char(*c)) || *c == ' ')
        .collect()
}

fn sanitize_restricted_charset(s: &str, allowed_chars: &[char]) -> String {
    deunicode::deunicode_with_tofu_cow(s, "")
        .chars()
        .filter(|c| is_alphanumeric(*c) || (allowed_chars.contains(c) && !is_illegal_filename_char(*c)))
        .collect()
}

// Characters illegal in Windows filenames (`<`, `>`, `:`, `"`, `/`, `\`, `|`, `?`, `*`, and ASCII
// control chars) plus Unix path separators (`/`). `deunicode` can emit them from valid Unicode
// names (e.g. `≥` -> `>=`, `≤` -> `<=`, `⋆` -> `*`, `“` -> `"`, `½` -> `1/2`, `∖` -> `\`).
fn is_illegal_filename_char(c: char) -> bool {
    c.is_ascii_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

// Shell glob metacharacters (`*`, `?`, `[`, `]`) that `non_ascii_graphical` also strips so
// transliterated names don't break shell globbing (issue #1896).
fn is_shell_glob_char(c: char) -> bool {
    matches!(c, '*' | '?' | '[' | ']')
}

// Guard generated names against trailing spaces/dots (invalid on Windows), `.`/`..` directory
// references, and Windows reserved DOS device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9).
fn ensure_valid_generated_name(name: String) -> String {
    let trimmed = name.trim_end_matches([' ', '.']);
    if trimmed.trim().is_empty() {
        return "empty".to_string();
    }
    let name = if trimmed.len() == name.len() {
        name
    } else {
        trimmed.to_string()
    };
    escape_windows_reserved_name(name)
}

fn is_windows_reserved_base(base: &str) -> bool {
    match base.len() {
        3 => {
            base.eq_ignore_ascii_case("con")
                || base.eq_ignore_ascii_case("prn")
                || base.eq_ignore_ascii_case("aux")
                || base.eq_ignore_ascii_case("nul")
        }
        4 => {
            let Some((&last, prefix)) = base.as_bytes().split_last() else {
                return false;
            };
            matches!(last, b'1'..=b'9') && (prefix.eq_ignore_ascii_case(b"com") || prefix.eq_ignore_ascii_case(b"lpt"))
        }
        _ => false,
    }
}

fn escape_windows_reserved_name(name: String) -> String {
    let first_part = name.split('.').next().unwrap_or(&name);
    let base = first_part.trim_end_matches(' ');
    if is_windows_reserved_base(base)
        && let Some(rest) = name.strip_prefix(base)
    {
        format!("{base}_{rest}")
    } else {
        name
    }
}

fn remove_duplicated_non_alphanumeric(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        result.push(c);

        if !c.is_alphanumeric() {
            // Skip consecutive identical non-alphanumeric characters
            while let Some(&next_c) = chars.peek() {
                if next_c == c {
                    chars.next();
                } else {
                    break;
                }
            }
        }
    }

    result
}

fn is_emoji(c: char) -> bool {
    let code = c as u32;
    matches!(code,
        // Misc symbols + pictographs
        0x231A..=0x231B |
        0x23E9..=0x23EC |
        0x23F0 |
        0x23F3 |
        0x25FD..=0x25FE |
        0x2600..=0x2604 |
        0x2614..=0x2615 |
        0x2648..=0x2653 |
        0x267F |
        0x2693 |
        0x26A1 |
        0x26AA..=0x26AB |
        0x26BD..=0x26BE |
        0x26C4..=0x26C8 |
        0x26CE |
        0x26D4 |
        0x26EA |
        0x26F2..=0x26F3 |
        0x26F5 |
        0x26FA |
        0x26FD |
        0x2705 |
        0x270A..=0x270B |
        0x2728 |
        0x274C |
        0x274E |
        0x2753..=0x2757 |
        0x2763..=0x2764 |
        0x2795..=0x2797 |
        0x27B0 |
        0x27BF |
        0x2B1B..=0x2B1C |
        0x2B50 |
        0x2B55 |

        // Enclosed characters
        0x1F004 |
        0x1F0CF |
        0x1F18E |
        0x1F191..=0x1F19A |
        0x1F201 |
        0x1F21A |
        0x1F22F |
        0x1F232..=0x1F23A |
        0x1F250..=0x1F251 |

        // Main emoji blocks
        0x1F300..=0x1F5FF |
        0x1F600..=0x1F64F |
        0x1F680..=0x1F6FF |
        0x1F900..=0x1F9FF |

        // Regional indicator symbols (flags)
        0x1F1E6..=0x1F1FF
    )
}

#[cfg(test)]
mod duplicated_chars_tests {
    use super::remove_duplicated_non_alphanumeric;

    #[test]
    fn keeps_repeated_unicode_letters_and_digits() {
        assert_eq!(remove_duplicated_non_alphanumeric("mot-àà"), "mot-àà");
        assert_eq!(remove_duplicated_non_alphanumeric("dec-٣٣"), "dec-٣٣");
        assert_eq!(remove_duplicated_non_alphanumeric("trail--dash"), "trail-dash");
    }
}

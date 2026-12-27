use std::{
    path::{Path, PathBuf, is_separator},
    process::Command,
};

use home::home_dir;

/// The program of a command line and its arguments as they were typed.
///
/// A path with spaces does not need quotes when the file exists.
pub(crate) fn split_command(command: &str) -> (PathBuf, &str) {
    let command = command.trim();
    if let Some((path, arguments)) = command.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
        return (PathBuf::from(expand_home(path)), arguments.trim_start());
    }
    let ends = command.match_indices(char::is_whitespace).map(|(idx, _)| idx);
    let existing = ends
        .clone()
        .chain([command.len()])
        .find(|end| is_program(Path::new(&expand_home(command.split_at(*end).0))));
    // Usually only a name, which the system looks for in PATH
    let end = existing.or_else(|| ends.clone().next()).unwrap_or(command.len());
    let (path, arguments) = command.split_at(end);
    (PathBuf::from(expand_home(path)), arguments.trim_start())
}

// Windows starts programs also without their extension
fn is_program(path: &Path) -> bool {
    path.is_file() || (cfg!(windows) && path.extension().is_none() && path.with_extension("exe").is_file())
}

/// Keeps the arguments when there are no new ones, and makes sure that they show where the files go.
pub(crate) fn replace_program(command: &str, path: &Path, new_arguments: &str) -> String {
    let arguments = if new_arguments.trim().is_empty() {
        split_command(command).1
    } else {
        new_arguments.trim()
    };
    let path = path.to_string_lossy();
    let path = if path.contains(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_string()
    };
    let files = if uses_placeholders(arguments) { "" } else { "%1 %2" };
    [path.as_str(), arguments, files]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn uses_placeholders(arguments: &str) -> bool {
    arguments.contains("%1") || arguments.contains("%2")
}

pub(crate) fn has_program(command: &str) -> bool {
    command.contains(|c: char| c != '"' && !c.is_whitespace())
}

pub(crate) fn program_name(command: &str) -> String {
    let (path, _) = split_command(command);
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .to_string()
}

pub(crate) fn build_command(command: &str, first: &Path, second: &Path) -> Command {
    let (program, arguments) = split_command(command);
    let (first, second) = (first.to_string_lossy(), second.to_string_lossy());

    let mut command = base_command(&program);
    command.args(
        split_arguments(arguments)
            .iter()
            .map(|a| fill_placeholders(&expand_home(a), &first, &second)),
    );
    if !uses_placeholders(arguments) {
        command.args([first.as_ref(), second.as_ref()]);
    }
    command
}

// Usually a shell does it, but none is used here
fn expand_home(text: &str) -> String {
    match (text.strip_prefix('~'), home_dir()) {
        (Some(rest), Some(home)) if rest.starts_with(is_separator) => format!("{}{rest}", home.to_string_lossy()),
        _ => text.to_string(),
    }
}

// Windows starts .bat and .cmd files itself, but refuses .ps1 files, and by default PowerShell does not run them either
fn base_command(path: &Path) -> Command {
    if !(cfg!(windows) && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ps1"))) {
        return Command::new(path);
    }
    let mut command = Command::new("powershell");
    command
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(path);
    command
}

// Backslash is not an escape character, because it is common in Windows paths
fn split_arguments(arguments: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current: Option<String> = None;
    let mut in_quotes = false;
    for c in arguments.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
            current.get_or_insert_default();
        } else if c.is_whitespace() && !in_quotes {
            result.extend(current.take());
        } else {
            current.get_or_insert_default().push(c);
        }
    }
    result.extend(current);
    result
}

// Single pass, so a file name that contains %1 or %2 is not changed
fn fill_placeholders(argument: &str, first: &str, second: &str) -> String {
    let mut result = String::with_capacity(argument.len() + first.len() + second.len());
    let mut rest = argument;
    while let Some((before, after)) = rest.split_once('%') {
        result.push_str(before);
        if let Some(after) = after.strip_prefix('1') {
            result.push_str(first);
            rest = after;
        } else if let Some(after) = after.strip_prefix('2') {
            result.push_str(second);
            rest = after;
        } else {
            result.push('%');
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    fn command_line(arguments: &str, first: &str, second: &str) -> Vec<String> {
        build_command(&format!("tool {arguments}"), Path::new(first), Path::new(second))
            .get_args()
            .map(|a| a.to_string_lossy().to_string())
            .collect()
    }

    #[test]
    fn files_are_added_at_the_end_without_placeholders() {
        assert_eq!(command_line("", "a b.png", "c.png"), ["a b.png", "c.png"]);
        assert_eq!(command_line("-m hstack", "a", "b"), ["-m", "hstack", "a", "b"]);
    }

    #[test]
    fn placeholders_choose_place_and_order() {
        assert_eq!(command_line("%2 --x %1", "a", "b"), ["b", "--x", "a"]);
        assert_eq!(command_line("--left=\"%1\"", "a b", "c"), ["--left=a b"]);
        assert_eq!(command_line("100% %1", "a", "b"), ["100%", "a"]);
    }

    #[test]
    fn placeholders_inside_file_names_are_kept() {
        assert_eq!(command_line("%1 %2", "x%2.png", "y%1.png"), ["x%2.png", "y%1.png"]);
    }

    #[test]
    fn arguments_are_split_on_whitespace_outside_quotes() {
        assert_eq!(
            split_arguments(r#"  /a "b c"  C:\dir\ "" d"e f"g "#),
            ["/a", "b c", r"C:\dir\", "", "de fg"]
        );
        assert!(split_arguments("  ").is_empty());
    }

    #[test]
    fn program_ends_at_quotes_or_the_first_space() {
        for (command, program, arguments) in [
            (
                r#" "/opt/my tools/diff"  -x "a b" "#,
                "/opt/my tools/diff",
                r#"-x "a b""#,
            ),
            ("meld --diff %1", "meld", "--diff %1"),
            ("meld", "meld", ""),
            ("/missing dir/tool -x", "/missing", "dir/tool -x"),
        ] {
            assert_eq!(split_command(command), (PathBuf::from(program), arguments), "{command}");
        }
        assert!(has_program("\"a b\" %1"));
        assert!(!has_program(" \"\" "));
    }

    #[test]
    fn existing_program_with_spaces_does_not_need_quotes() {
        let program = env::temp_dir().join(format!("krokiet my own {}.exe", process::id()));
        fs::write(&program, "").unwrap();
        let text = program.to_string_lossy();

        assert_eq!(
            split_command(&format!("{text} -m %1 %2")),
            (program.clone(), "-m %1 %2")
        );
        assert_eq!(split_command(&text), (program.clone(), ""));
        assert_eq!(
            program_name(&format!("{text} -m")),
            format!("krokiet my own {}", process::id())
        );
        if cfg!(windows) {
            let without_extension = program.with_extension("");
            let command = format!("{} -m", without_extension.to_string_lossy());
            assert_eq!(split_command(&command), (without_extension, "-m"));
        }

        assert_eq!(
            replace_program("meld -m  %1", &program, ""),
            format!("\"{text}\" -m  %1")
        );
        fs::remove_file(&program).unwrap();
    }

    #[test]
    fn chosen_program_gets_both_files() {
        for (command, new_arguments, expected) in [
            ("", "", "/bin/new %1 %2"),
            ("meld -m", "", "/bin/new -m %1 %2"),
            ("meld -m %2", "", "/bin/new -m %2"),
            ("meld -m %2", " --diff ", "/bin/new --diff %1 %2"),
            ("meld", "--left=%1", "/bin/new --left=%1"),
        ] {
            assert_eq!(
                replace_program(command, Path::new("/bin/new"), new_arguments),
                expected,
                "{command}"
            );
        }
    }

    #[test]
    fn home_folder_is_expanded_only_at_the_start() {
        let home = home_dir().unwrap().to_string_lossy().to_string();
        assert_eq!(
            split_command("~/tools/swap.sh -x").0,
            PathBuf::from(format!("{home}/tools/swap.sh"))
        );
        assert_eq!(
            command_line("~/swap.sh a~/b ~other/c ~ %1", "~/a", "b"),
            [format!("{home}/swap.sh").as_str(), "a~/b", "~other/c", "~", "~/a"]
        );
    }

    #[test]
    fn powershell_scripts_are_started_by_powershell_on_windows() {
        let command = build_command(r#""C:\my tools\swap.PS1" -x"#, Path::new("a b"), Path::new("c"));
        let args = command.get_args().collect::<Vec<_>>();
        if cfg!(windows) {
            assert_eq!(command.get_program(), "powershell");
            assert_eq!(
                args[args.len() - 5..],
                ["-File", r"C:\my tools\swap.PS1", "-x", "a b", "c"]
            );
        } else {
            assert_eq!(command.get_program(), r"C:\my tools\swap.PS1");
            assert_eq!(args, ["-x", "a b", "c"]);
        }
    }
}

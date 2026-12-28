use std::{
    borrow::Cow,
    ffi::OsStr,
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
    ["%1", "%2", "%*"]
        .iter()
        .any(|placeholder| arguments.contains(placeholder))
}

/// Fewest files of a program that takes any number of them, or nothing for a program that takes two.
pub(crate) fn min_number_of_files(command: &str) -> Option<usize> {
    // Runs on every click, while splitting reads the disk
    if !command.contains("%*") {
        return None;
    }
    let (_, arguments) = split_command(command);
    arguments
        .contains("%*")
        .then(|| if arguments.contains("%2") { 2 } else { 1 })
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

pub(crate) fn build_command(command: &str, files: &[PathBuf]) -> Command {
    let (program, arguments) = split_command(command);
    let files = files.iter().map(|file| file.to_string_lossy()).collect::<Vec<_>>();

    let mut command = base_command(&program);
    for argument in split_arguments(arguments) {
        let argument = expand_home(&argument);
        if argument.contains("%*") {
            command.args(files.iter().map(|file| fill_placeholders(&argument, &files, file)));
        } else {
            command.arg(fill_placeholders(&argument, &files, ""));
        }
    }
    if !uses_placeholders(arguments) {
        command.args(files.iter().map(AsRef::as_ref));
    }
    command
}

/// Windows limits the length of a command line, and cmd.exe, which runs .bat and .cmd files, does not even report it.
pub(crate) fn is_too_long(command: &Command) -> bool {
    let is_batch_file = Path::new(command.get_program())
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"));
    let limit = if is_batch_file { 8191 } else { 32767 };
    cfg!(windows) && command_line_length(command, is_batch_file) > limit
}

// Not less than the real one, which has quotes only where they are needed
fn command_line_length(command: &Command, is_batch_file: bool) -> usize {
    // `cmd.exe /e:ON /v:OFF /d /c "` with the full path of cmd.exe, and % is escaped as %%cd:~,%
    let (start, percent) = if is_batch_file { (300, 8) } else { (0, 1) };
    let length = |text: &OsStr| {
        let text = text.to_string_lossy();
        let characters = text.encode_utf16().count() + text.matches('%').count() * (percent - 1);
        characters + "\"\" ".len()
    };
    start + length(command.get_program()) + command.get_args().map(length).sum::<usize>()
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

// Single pass, so a file name that contains a placeholder is not changed
fn fill_placeholders(argument: &str, files: &[Cow<'_, str>], current: &str) -> String {
    let file = |idx: usize| files.get(idx).map_or("", AsRef::as_ref);
    let mut result = String::new();
    let mut rest = argument;
    while let Some((before, after)) = rest.split_once('%') {
        result.push_str(before);
        let placeholders = [('1', file(0)), ('2', file(1)), ('*', current)];
        let filled = placeholders
            .into_iter()
            .find_map(|(name, text)| Some((text, after.strip_prefix(name)?)));
        let (text, after) = filled.unwrap_or(("%", after));
        result.push_str(text);
        rest = after;
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    fn command_line(arguments: &str, first: &str, second: &str) -> Vec<String> {
        command_line_of(arguments, &[first, second])
    }

    fn command_line_of(arguments: &str, files: &[&str]) -> Vec<String> {
        let files = files.iter().map(PathBuf::from).collect::<Vec<_>>();
        build_command(&format!("tool {arguments}"), &files)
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
    fn all_files_are_separate_arguments() {
        let files = ["a b", "c", "d"];
        assert_eq!(command_line_of("-x %* -y", &files), ["-x", "a b", "c", "d", "-y"]);
        assert_eq!(command_line_of("\"%*\"", &files), files);
        assert_eq!(command_line_of("--in=%*", &files), ["--in=a b", "--in=c", "--in=d"]);
        assert_eq!(command_line_of("--first=%1 %*", &["a"]), ["--first=a", "a"]);
    }

    #[test]
    fn placeholders_tell_the_number_of_files() {
        for (command, expected) in [
            ("tool", None),
            ("tool %1", None),
            ("tool %1 %2", None),
            ("tool %*", Some(1)),
            ("tool --first=%1 %*", Some(1)),
            ("tool %2 %*", Some(2)),
            ("\"/dir %*/tool\" %1", None),
        ] {
            assert_eq!(min_number_of_files(command), expected, "{command}");
        }
    }

    #[test]
    fn too_long_command_is_recognized_on_windows() {
        let is_too_long = |program: &str, length: usize| {
            is_too_long(&build_command(
                &format!("{program} %*"),
                &[PathBuf::from("a".repeat(length))],
            ))
        };
        for (program, length, expected) in [
            ("tool.cmd", 7800, false),
            ("tool.cmd", 8191, true),
            ("tool.exe", 32700, false),
            ("tool.exe", 32767, true),
        ] {
            assert_eq!(
                is_too_long(program, length),
                expected && cfg!(windows),
                "{program} {length}"
            );
        }
    }

    #[test]
    fn placeholders_inside_file_names_are_kept() {
        assert_eq!(command_line("%1 %2", "x%2.png", "y%1.png"), ["x%2.png", "y%1.png"]);
        assert_eq!(command_line("%*", "x%*.png", "y%1.png"), ["x%*.png", "y%1.png"]);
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
            ("meld %*", "", "/bin/new %*"),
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
        let command = build_command(r#""C:\my tools\swap.PS1" -x"#, &["a b".into(), "c".into()]);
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

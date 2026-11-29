use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use slint::ComponentHandle;

use super::{RemoteError, RemoteSettings, ssh};
use crate::connect_row_selection::clipboard::set_clipboard;
use crate::{Callabler, GuiState, MainWindow, Settings, flk};

#[derive(Default)]
struct SetupCommands {
    generate: Option<String>,
    install: Option<String>,
    install_ready: bool,
    notice: Option<String>,
}

pub(super) fn connect(app: &MainWindow) {
    let weak = app.as_weak();
    app.global::<Callabler>().on_test_remote_ssh(move || {
        let app = weak.upgrade().expect("Krokiet window must be live when testing SSH");
        test_connection(&app);
    });

    let weak = app.as_weak();
    app.global::<Callabler>().on_run_remote_ssh_setup(move |generate| {
        let app = weak.upgrade().expect("Krokiet window must be live when launching SSH setup");
        launch_setup(&app, generate);
    });
    app.global::<Callabler>().on_copy_remote_ssh_command(|command| set_clipboard(command.to_string()));
    app.global::<GuiState>().set_remote_ssh_can_open_terminal(cfg!(target_os = "macos"));
}

fn test_connection(app: &MainWindow) {
    let gui = app.global::<GuiState>();
    if gui.get_remote_ssh_test_pending() {
        return;
    }
    let config = RemoteSettings::from_gui(&app.global::<Settings>());
    gui.set_remote_ssh_test_pending(true);
    gui.set_remote_ssh_status(flk!("rust_remote_ssh_testing").into());
    show_commands(&gui, SetupCommands::default());
    let weak = app.as_weak();
    thread::spawn(move || {
        let check = config.validate_host().and_then(|()| ssh::check_connection(&config.host));
        let commands = match &check {
            Err(RemoteError::Command(reason)) if can_set_up_key(reason) => discover_commands(&config.host),
            _ => SetupCommands::default(),
        };
        if let Err(err) = weak.upgrade_in_event_loop(move |app| {
            let gui = app.global::<GuiState>();
            gui.set_remote_ssh_test_pending(false);
            if config.host != RemoteSettings::from_gui(&app.global::<Settings>()).host {
                return;
            }
            let status = match check {
                Ok(()) => flk!("rust_remote_ssh_test_ok"),
                Err(err) => flk!("rust_remote_ssh_test_failed", reason = err.to_string()),
            };
            gui.set_remote_ssh_status(status.into());
            show_commands(&gui, commands);
        }) {
            log::debug!("Krokiet window closed during SSH test: {err}");
        }
    });
}

fn show_commands(gui: &GuiState, commands: SetupCommands) {
    gui.set_remote_ssh_generate_command(commands.generate.unwrap_or_default().into());
    gui.set_remote_ssh_install_command(commands.install.unwrap_or_default().into());
    gui.set_remote_ssh_install_ready(commands.install_ready);
    gui.set_remote_ssh_setup_notice(commands.notice.unwrap_or_default().into());
}

fn can_set_up_key(reason: &str) -> bool {
    if reason.contains("REMOTE HOST IDENTIFICATION HAS CHANGED") || reason.contains("REVOKED HOST KEY") {
        return false;
    }
    [
        "Permission denied",
        "Too many authentication failures",
        "No supported authentication methods",
        "Host key verification failed",
    ]
    .iter()
    .any(|message| reason.contains(message))
}

fn discover_commands(host: &str) -> SetupCommands {
    let Some(home) = home::home_dir() else {
        return setup_notice(flk!("rust_remote_ssh_home_unavailable"));
    };
    let config = match Command::new("ssh").args(["-G", "-T", "--", host]).output() {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).into_owned(),
        Ok(output) => return setup_notice(String::from_utf8_lossy(&output.stderr).trim().to_owned()),
        Err(err) => return setup_notice(err.to_string()),
    };
    commands_for_keys(host, &home, &config)
}

fn commands_for_keys(host: &str, home: &Path, config: &str) -> SetupCommands {
    let candidates: Vec<_> = config
        .lines()
        .filter_map(|line| expand_identity(line.strip_prefix("identityfile ")?, host, home, config))
        .collect();
    if let Some(public) = candidates
        .iter()
        .map(|path| {
            if path.extension().is_some_and(|extension| extension == "pub") {
                path.clone()
            } else {
                public_key_path(path)
            }
        })
        .find(|path| path.is_file())
    {
        return SetupCommands {
            install: Some(copy_id_command(&public, host)),
            install_ready: true,
            ..SetupCommands::default()
        };
    }

    let default = default_key(home);
    let public = public_key_path(&default);
    if public.is_file() {
        return SetupCommands {
            install: Some(copy_id_command(&public, host)),
            install_ready: true,
            notice: Some(flk!("rust_remote_ssh_identity_config")),
            ..SetupCommands::default()
        };
    }
    if let Some(existing) = candidates.iter().chain(std::iter::once(&default)).find(|path| key_path_exists(path)) {
        return setup_notice(flk!("rust_remote_ssh_public_key_missing", path = public_key_path(existing).display().to_string()));
    }
    if key_path_exists(&public) {
        return setup_notice(flk!("rust_remote_ssh_public_key_missing", path = public.display().to_string()));
    }
    SetupCommands {
        generate: Some("ssh-keygen -t ed25519".to_string()),
        install: Some(copy_id_command(&public, host)),
        notice: Some(flk!("rust_remote_ssh_keygen_hint")),
        ..SetupCommands::default()
    }
}

fn setup_notice(message: String) -> SetupCommands {
    SetupCommands {
        notice: Some(message),
        ..SetupCommands::default()
    }
}

fn expand_identity(identity: &str, host: &str, home: &Path, config: &str) -> Option<PathBuf> {
    let option = |key| {
        config.lines().find_map(|line| {
            let (name, value) = line.split_once(' ')?;
            (name == key).then_some(value)
        })
    };
    let mut result = String::new();
    let mut chars = identity.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            result.push(c);
            continue;
        }
        result.push_str(match chars.next()? {
            '%' => "%",
            'd' => home.to_str()?,
            'h' => option("hostname")?,
            'n' => host.rsplit('@').next()?,
            'p' => option("port")?,
            'r' => option("user")?,
            _ => return None,
        });
    }
    if let Some(path) = result.strip_prefix("~/") {
        Some(home.join(path))
    } else if result.starts_with('~') || result == "none" {
        None
    } else {
        Some(PathBuf::from(result))
    }
}

fn key_path_exists(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(err) if err.kind() == std::io::ErrorKind::NotFound)
}

fn default_key(home: &Path) -> PathBuf {
    home.join(".ssh").join("id_ed25519")
}

fn public_key_path(private: &Path) -> PathBuf {
    let mut name = private.as_os_str().to_os_string();
    name.push(".pub");
    PathBuf::from(name)
}

fn copy_id_command(public: &Path, host: &str) -> String {
    format!("ssh-copy-id -o BatchMode=no -i {} {}", terminal_quote(&public.to_string_lossy()), terminal_quote(host))
}

fn terminal_quote(argument: &str) -> String {
    if cfg!(windows) {
        format!("'{}'", argument.replace('\'', "''"))
    } else {
        ssh::quote(argument)
    }
}

fn launch_setup(app: &MainWindow, generate: bool) {
    let gui = app.global::<GuiState>();
    let command = if generate {
        gui.get_remote_ssh_generate_command()
    } else if gui.get_remote_ssh_install_ready() {
        gui.get_remote_ssh_install_command()
    } else {
        return;
    };
    if command.is_empty() {
        return;
    }

    if generate {
        let can_generate = home::home_dir().is_some_and(|home| {
            let path = default_key(&home);
            !key_path_exists(&path) && !key_path_exists(&public_key_path(&path))
        });
        if !can_generate {
            test_connection(app);
            return;
        }
    }

    let weak = app.as_weak();
    let command = command.to_string();
    thread::spawn(move || {
        if let Err(err) = open_terminal(&command)
            && let Err(callback_err) = weak.upgrade_in_event_loop(move |app| {
                app.invoke_show_error_popup(flk!("rust_remote_ssh_terminal_failed", reason = err).into());
            })
        {
            log::debug!("Krokiet window closed before terminal error could be displayed: {callback_err}");
        }
    });
}

#[cfg(target_os = "macos")]
fn open_terminal(command: &str) -> Result<(), String> {
    const SCRIPT: &str = "on run argv\n tell application \"Terminal\"\n activate\n do script (item 1 of argv)\n end tell\nend run";
    let output = Command::new("/usr/bin/osascript").args(["-e", SCRIPT, command]).output().map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

#[cfg(not(target_os = "macos"))]
fn open_terminal(_command: &str) -> Result<(), String> {
    Err(flk!("rust_remote_ssh_terminal_unsupported"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_setup_for_authentication_and_first_use() {
        assert!(can_set_up_key("Permission denied (publickey,password)."));
        assert!(can_set_up_key("Host key verification failed."));
        assert!(!can_set_up_key("Connection refused"));
        assert!(!can_set_up_key("REMOTE HOST IDENTIFICATION HAS CHANGED\nHost key verification failed."));
    }

    #[test]
    fn resolves_configured_identity_paths_and_preserves_key_extensions() {
        let config = "hostname nas.example\nuser admin\nport 2222\n";
        let home = Path::new("/home/user");
        let path = expand_identity("~/keys/%r's NAS key.%p", "nas", home, config).unwrap();
        assert_eq!(path, home.join("keys").join("admin's NAS key.2222"));
        assert_eq!(public_key_path(&path), home.join("keys").join("admin's NAS key.2222.pub"));
    }

    #[cfg(unix)]
    #[test]
    fn offers_generation_only_when_no_configured_key_exists() {
        let temp = Command::new("mktemp").arg("-d").output().unwrap();
        assert!(temp.status.success());
        let temp = String::from_utf8(temp.stdout).unwrap();
        let home = Path::new(temp.trim_end());
        let private = home.join("NAS key");
        let public = public_key_path(&private);
        let config = "identityfile ~/NAS key\n";

        let missing = commands_for_keys("nas", home, config);
        assert!(missing.generate.is_some());
        assert!(missing.install.is_some());
        assert!(!missing.install_ready);

        std::fs::write(&private, "").unwrap();
        let protected = commands_for_keys("nas", home, config);
        assert!(protected.generate.is_none());
        assert!(protected.notice.is_some());

        std::fs::write(&public, "").unwrap();
        let existing = commands_for_keys("nas", home, config);
        assert!(existing.generate.is_none());
        assert!(existing.install_ready);
        assert_eq!(existing.install.as_deref(), Some(copy_id_command(&public, "nas").as_str()));

        std::fs::remove_dir_all(home).unwrap();
    }
}

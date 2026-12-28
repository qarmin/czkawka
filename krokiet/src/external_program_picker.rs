use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct PickedProgram {
    pub path: PathBuf,
    /// Only shortcuts on Windows have them.
    pub arguments: String,
}

#[cfg(not(windows))]
pub(crate) fn pick_program(folder: Option<&Path>) -> Option<PickedProgram> {
    let mut dialog = rfd::FileDialog::new();
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    dialog.pick_file().map(|path| PickedProgram {
        path,
        ..Default::default()
    })
}

#[cfg(windows)]
pub(crate) use with_shortcuts::pick_program;

// The dialog of rfd returns the target of a chosen shortcut, so its arguments are lost
#[cfg(windows)]
mod with_shortcuts {
    use log::error;
    use windows::{
        Win32::{
            Foundation::{ERROR_CANCELLED, PROPERTYKEY},
            Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath},
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
                CoUninitialize,
            },
            UI::Shell::{
                FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FileOpenDialog, IFileOpenDialog, IShellItem, IShellItem2,
                SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
        },
        core::{HSTRING, Interface, PWSTR, Result},
    };

    use super::{Path, PathBuf, PickedProgram};

    pub(super) struct ComLibrary;

    impl ComLibrary {
        pub(super) fn start() -> Result<Self> {
            // SAFETY: `Drop` balances every successful call, on the same thread, because the pointer types used with it are not Send
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
            Ok(Self)
        }
    }

    impl Drop for ComLibrary {
        fn drop(&mut self) {
            // SAFETY: Created only after a successful CoInitializeEx
            unsafe { CoUninitialize() };
        }
    }

    pub(crate) fn pick_program(folder: Option<&Path>) -> Option<PickedProgram> {
        match show_dialog(folder) {
            Ok(picked) => Some(picked),
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => None,
            Err(e) => {
                error!("Failed to choose an external program: {e}");
                None
            }
        }
    }

    fn show_dialog(folder: Option<&Path>) -> Result<PickedProgram> {
        let _com = ComLibrary::start()?;
        let mut folder = folder.map(Path::to_path_buf);
        loop {
            let picked = read_item(&choose_item(folder.as_deref())?)?;
            // A shortcut to a folder is only a way to get there
            if !picked.path.is_dir() {
                return Ok(picked);
            }
            folder = Some(picked.path);
        }
    }

    fn choose_item(folder: Option<&Path>) -> Result<IShellItem> {
        // SAFETY: COM is initialized by the caller, and every pointer comes from a call that succeeded
        unsafe {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS)?;
            if let Some(folder) = folder {
                dialog.SetFolder(&item_from_path(folder)?)?;
            }
            dialog.Show(None)?;
            dialog.GetResult()
        }
    }

    pub(super) fn item_from_path(path: &Path) -> Result<IShellItem> {
        // SAFETY: The path is a valid string for the whole call
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }
    }

    pub(super) fn read_item(item: &IShellItem) -> Result<PickedProgram> {
        // SAFETY: The returned string is owned by `take_string`
        let path = PathBuf::from(take_string(unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?));
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            return Ok(PickedProgram {
                path,
                ..Default::default()
            });
        }
        let item: IShellItem2 = item.cast()?;
        // SAFETY: The returned string is owned by `take_string`
        let property = |key: &PROPERTYKEY| unsafe { item.GetString(key) }.map(take_string);
        Ok(PickedProgram {
            path: property(&PKEY_Link_TargetParsingPath)?.into(),
            // Missing when the shortcut has none
            arguments: property(&PKEY_Link_Arguments).unwrap_or_default(),
        })
    }

    fn take_string(text: PWSTR) -> String {
        // SAFETY: Called only with strings just returned by the shell, which the receiver has to free
        unsafe {
            let result = String::from_utf16_lossy(text.as_wide());
            CoTaskMemFree(Some(text.as_ptr().cast()));
            result
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::{env, fs, path::Path, process};

    use windows::{
        Win32::{
            System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile},
            UI::Shell::{IShellLinkW, ShellLink},
        },
        core::{HSTRING, Interface},
    };

    use super::{
        PickedProgram,
        with_shortcuts::{ComLibrary, item_from_path, read_item},
    };

    #[test]
    fn shortcut_gives_its_target_and_arguments() {
        let _com = ComLibrary::start().unwrap();
        let folder = env::temp_dir().join(format!("krokiet shortcut {}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("my tool.exe");
        fs::write(&program, "").unwrap();
        // The shell returns long names also when the temporary folder is given with a short one
        let with_long_names = |picked: PickedProgram| PickedProgram {
            path: fs::canonicalize(&picked.path).unwrap(),
            ..picked
        };
        let read = |path: &Path| with_long_names(read_item(&item_from_path(path).unwrap()).unwrap());
        let picked = |arguments: &str| {
            with_long_names(PickedProgram {
                path: program.clone(),
                arguments: arguments.to_string(),
            })
        };

        assert_eq!(read(&program), picked(""));
        for arguments in ["", r#"-m "a b" %1"#] {
            let shortcut = folder.join("Tool.lnk");
            // SAFETY: COM is initialized and all strings live until the calls return
            unsafe {
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                link.SetPath(&HSTRING::from(program.as_path())).unwrap();
                link.SetArguments(&HSTRING::from(arguments)).unwrap();
                let file: IPersistFile = link.cast().unwrap();
                file.Save(&HSTRING::from(shortcut.as_path()), true).unwrap();
            }
            assert_eq!(read(&shortcut), picked(arguments));
        }
        fs::remove_dir_all(&folder).unwrap();
    }
}

//! Opening a result file or its folder with the system.

use std::path::Path;

#[cfg(not(target_os = "android"))]
pub fn open_file(path: &str) -> Result<(), String> {
    launch(path)
}

#[cfg(not(target_os = "android"))]
pub fn open_folder(path: &str) -> Result<(), String> {
    match Path::new(path).parent() {
        Some(parent) => launch(&parent.to_string_lossy()),
        None => Err(format!("{path} has no folder")),
    }
}

/// Opens a folder in the file manager.
#[cfg(not(target_os = "android"))]
pub fn open_directory(path: &str) -> Result<(), String> {
    launch(path)
}

#[cfg(target_os = "android")]
pub fn open_directory(path: &str) -> Result<(), String> {
    let uri = document_folder_uri(path).ok_or_else(|| {
        log::warn!("open folder: {path} is on an unknown storage");
        format!("Cannot open {path}: unknown storage")
    })?;
    log::info!("open folder: {path} as {uri}");
    crate::open_android::view_directory(&uri).map_err(|error| {
        log::error!("open folder: {path}: {error}");
        format!("Cannot open {path}: {error}")
    })
}

#[cfg(any(target_os = "android", test))]
mod document {
    const PRIMARY_ROOTS: [&str; 2] = ["/storage/emulated/0", "/sdcard"];
    const STORAGE_ROOT: &str = "/storage";
    const DOCUMENT_URI_PREFIX: &str = "content://com.android.externalstorage.documents/document/";

    /// The `DocumentsUI` address of a folder: `<volume>:<subpath>` as the document id, with `:` and `/` percent-encoded.
    pub(super) fn document_folder_uri(path: &str) -> Option<String> {
        let path = path.trim_end_matches('/');
        let (volume, sub) = PRIMARY_ROOTS
            .iter()
            .find_map(|root| strip_root(path, root).map(|sub| ("primary", sub)))
            .or_else(|| {
                let rest = strip_root(path, STORAGE_ROOT)?.trim_start_matches('/');
                let (volume, sub) = rest.split_once('/').unwrap_or((rest, ""));
                (!volume.is_empty()).then_some((volume, sub))
            })?;
        Some(format!("{DOCUMENT_URI_PREFIX}{volume}%3A{}", sub.replace('/', "%2F")))
    }

    fn strip_root<'a>(path: &'a str, root: &str) -> Option<&'a str> {
        let rest = path.strip_prefix(root)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| rest.trim_start_matches('/'))
    }
}

#[cfg(target_os = "android")]
use document::document_folder_uri;

/// Opens a web page in the browser.
#[cfg(not(target_os = "android"))]
pub fn open_url(url: &str) -> Result<(), String> {
    launch(url)
}

#[cfg(target_os = "android")]
pub fn open_url(url: &str) -> Result<(), String> {
    log::info!("open url: {url}");
    zelazo::android::browser::open_url(url).map_err(|error| {
        log::error!("open url: {url}: {error}");
        format!("Cannot open {url}: {error}")
    })
}

#[cfg(not(target_os = "android"))]
fn launch(target: &str) -> Result<(), String> {
    std::process::Command::new("xdg-open")
        .arg(czkawka_core::common::text_to_path(target).as_ref())
        .spawn()
        .map(drop)
        .map_err(|error| format!("Cannot open {target}: {error}"))
}

/// Opens the file in the viewer app; when the `MediaStore` does not know it, its folder is opened instead.
#[cfg(target_os = "android")]
pub fn open_file(path: &str) -> Result<(), String> {
    match crate::open_android::view_file(path) {
        Ok(true) => Ok(()),
        Ok(false) => {
            log::info!("open file: falling back to the folder of {path}");
            open_folder(path)
        }
        Err(error) => {
            log::error!("open file: {path}: {error}");
            Err(format!("Cannot open {path}: {error}"))
        }
    }
}

#[cfg(target_os = "android")]
pub fn open_folder(path: &str) -> Result<(), String> {
    match Path::new(path).parent() {
        Some(parent) => open_directory(&parent.to_string_lossy()),
        None => Err(format!("{path} has no folder")),
    }
}

#[cfg(test)]
mod tests {
    use super::document::document_folder_uri;

    #[test]
    fn document_uris_follow_the_documents_ui_scheme() {
        let base = "content://com.android.externalstorage.documents/document/";
        assert_eq!(
            document_folder_uri("/storage/emulated/0/DCIM/Camera").unwrap(),
            format!("{base}primary%3ADCIM%2FCamera")
        );
        assert_eq!(document_folder_uri("/sdcard").unwrap(), format!("{base}primary%3A"));
        assert_eq!(
            document_folder_uri("/storage/FAEB-190A/Music/").unwrap(),
            format!("{base}FAEB-190A%3AMusic")
        );
        assert_eq!(
            document_folder_uri("/storage/FAEB-190A").unwrap(),
            format!("{base}FAEB-190A%3A")
        );
        assert!(document_folder_uri("/home/user").is_none());
    }
}

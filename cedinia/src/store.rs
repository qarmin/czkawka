//! The directories and the settings kept between runs, as one JSON file in the configuration folder of `czkawka_core`.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use czkawka_core::{common::config_cache_path::get_config_cache_path, tools::temporary::DEFAULT_TEMP_EXTENSIONS_STR};
use serde::{Deserialize, Serialize};

use crate::{Choices, FilterField, backend, options::BrokenTypes};

const FILE_NAME: &str = "cedinia.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub included: Vec<String>,
    pub excluded: Vec<String>,
    /// The included folders that hold originals; each is also in `included`.
    pub referenced: Vec<String>,
    pub use_cache: bool,
    pub recursive: bool,
    pub dark: bool,
    /// The tag of the language of the texts; empty follows the system.
    pub language: String,
    /// The size of the window of the last desktop run, in units of layout.
    pub window: Option<(u32, u32)>,
    #[serde(with = "size_name::min")]
    pub min_size: usize,
    #[serde(with = "size_name::max")]
    pub max_size: usize,
    pub ignore_hidden: bool,
    pub notify: bool,
    pub notify_only_background: bool,
    /// Comma separated, as typed: patterns of paths to skip, and the extensions to keep or to skip.
    pub excluded_items: String,
    pub allowed_extensions: String,
    pub excluded_extensions: String,
    pub choices: Choices,
    pub broken: BrokenTypes,
    /// The endings that make a file temporary, comma separated, as typed; empty means the list of the core.
    pub temporary_extensions: String,
    pub ignore_same_size: bool,
    pub ignore_same_resolution: bool,
    pub name_uppercase_ext: bool,
    pub name_emoji: bool,
    pub name_spaces: bool,
    pub name_non_ascii: bool,
    pub name_duplicated: bool,
    pub music_title: bool,
    pub music_artist: bool,
    pub music_year: bool,
    pub music_length: bool,
    pub music_genre: bool,
    pub music_bitrate: bool,
    pub music_approximate: bool,
    pub accurate_categories: bool,
    pub ignore_excluded_items: bool,
    pub gallery_cover: bool,
}

impl Prefs {
    pub fn filter(&self, field: FilterField) -> &str {
        match field {
            FilterField::ExcludedItems => &self.excluded_items,
            FilterField::AllowedExtensions => &self.allowed_extensions,
            FilterField::ExcludedExtensions => &self.excluded_extensions,
            FilterField::TemporaryExtensions => &self.temporary_extensions,
        }
    }

    pub fn filter_mut(&mut self, field: FilterField) -> &mut String {
        match field {
            FilterField::ExcludedItems => &mut self.excluded_items,
            FilterField::AllowedExtensions => &mut self.allowed_extensions,
            FilterField::ExcludedExtensions => &mut self.excluded_extensions,
            FilterField::TemporaryExtensions => &mut self.temporary_extensions,
        }
    }

    /// Indexes of the size choices come from a file, so they are brought into range.
    fn clamped(mut self) -> Self {
        self.min_size = self.min_size.min(crate::MIN_SIZES.len() - 1);
        self.max_size = self.max_size.min(crate::MAX_SIZES.len() - 1);
        self
    }
}

const MIN_SIZE_NAMES: [&str; 5] = ["none", "1kb", "8kb", "64kb", "1mb"];
const MAX_SIZE_NAMES: [&str; 5] = ["16kb", "1mb", "10mb", "100mb", "unlimited"];

/// Size limits are stored by name by name; a plain index from older files is still read.
mod size_name {
    use serde::{Deserialize, Deserializer, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Stored {
        Name(String),
        Index(usize),
    }

    fn read<'de, D: Deserializer<'de>>(deserializer: D, names: &[&str]) -> Result<usize, D::Error> {
        Ok(match Stored::deserialize(deserializer)? {
            Stored::Name(name) => names.iter().position(|known| *known == name).unwrap_or(0),
            Stored::Index(index) => index,
        })
    }

    fn write<S: Serializer>(serializer: S, names: &[&str], index: usize) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(names.get(index).or_else(|| names.first()).copied().unwrap_or_default())
    }

    pub mod min {
        use super::{Deserializer, Serializer};

        #[expect(clippy::trivially_copy_pass_by_ref, reason = "the signature serde(with) requires")]
        pub fn serialize<S: Serializer>(index: &usize, serializer: S) -> Result<S::Ok, S::Error> {
            super::write(serializer, &super::super::MIN_SIZE_NAMES, *index)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
            super::read(deserializer, &super::super::MIN_SIZE_NAMES)
        }
    }

    pub mod max {
        use super::{Deserializer, Serializer};

        #[expect(clippy::trivially_copy_pass_by_ref, reason = "the signature serde(with) requires")]
        pub fn serialize<S: Serializer>(index: &usize, serializer: S) -> Result<S::Ok, S::Error> {
            super::write(serializer, &super::super::MAX_SIZE_NAMES, *index)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<usize, D::Error> {
            super::read(deserializer, &super::super::MAX_SIZE_NAMES)
        }
    }
}

const HIDDEN_DEFAULT: &str = "*/.*";

impl Default for Prefs {
    fn default() -> Self {
        Self {
            included: vec![crate::default_root()],
            excluded: Vec::new(),
            referenced: Vec::new(),
            window: None,
            use_cache: true,
            recursive: true,
            dark: true,
            language: String::new(),
            min_size: 0,
            max_size: crate::MAX_SIZES.len() - 1,
            ignore_hidden: true,
            notify: false,
            notify_only_background: true,
            excluded_items: if cfg!(target_os = "android") {
                String::new()
            } else {
                HIDDEN_DEFAULT.to_owned()
            },
            allowed_extensions: String::new(),
            excluded_extensions: String::new(),
            choices: Choices::default(),
            broken: BrokenTypes::default(),
            temporary_extensions: DEFAULT_TEMP_EXTENSIONS_STR.to_owned(),
            ignore_same_size: false,
            ignore_same_resolution: false,
            name_uppercase_ext: true,
            name_emoji: true,
            name_spaces: true,
            name_non_ascii: true,
            name_duplicated: true,
            music_title: true,
            music_artist: true,
            music_year: false,
            music_length: false,
            music_genre: false,
            music_bitrate: false,
            music_approximate: false,
            accurate_categories: false,
            ignore_excluded_items: false,
            gallery_cover: false,
        }
    }
}

/// The settings file, or `None` where `czkawka_core` found no configuration folder.
pub fn default_path() -> Option<PathBuf> {
    backend::init_paths(None);
    get_config_cache_path().map(|paths| paths.config_folder.join(FILE_NAME))
}

/// What the file holds; a missing or broken file gives the defaults, so that the application always starts.
pub fn load(path: &Path) -> Prefs {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<Prefs>(&text).map_or_else(
            |error| {
                log::warn!("the settings file {path:?} is broken, using the defaults: {error}");
                Prefs::default()
            },
            Prefs::clamped,
        ),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("cannot read the settings file {path:?}: {error}");
            }
            Prefs::default()
        }
    }
}

pub fn save(path: &Path, saved: &Prefs) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let text = serde_json::to_string_pretty(saved).map_err(io::Error::other)?;
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_limits_are_stored_by_name_and_old_indexes_load() {
        let saved = Prefs {
            min_size: 3,
            max_size: 1,
            ..Prefs::default()
        };
        let text = serde_json::to_string(&saved).unwrap();
        assert!(text.contains("\"min_size\":\"64kb\"") && text.contains("\"max_size\":\"1mb\""));
        assert_eq!(serde_json::from_str::<Prefs>(&text).unwrap(), saved);

        let old = serde_json::from_str::<Prefs>(r#"{"min_size": 2, "max_size": 99}"#)
            .unwrap()
            .clamped();
        assert_eq!((old.min_size, old.max_size), (2, crate::MAX_SIZES.len() - 1));
    }
}

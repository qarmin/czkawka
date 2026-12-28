use std::path::PathBuf;

use czkawka_core::common::items::{DEFAULT_EXCLUDED_DIRECTORIES, DEFAULT_EXCLUDED_ITEMS};
use serde::{Deserialize, Serialize};

pub const DEFAULT_MINIMUM_SIZE_KB: i32 = 16;
pub const DEFAULT_MAXIMUM_SIZE_KB: i32 = i32::MAX;
pub const DEFAULT_MAXIMUM_SIZE_KB_I64: i64 = DEFAULT_MAXIMUM_SIZE_KB as i64;

fn default_included_paths() -> Vec<PathBuf> {
    let root = if cfg!(unix) { "/" } else { "C:\\" };
    vec![
        std::env::home_dir()
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from(root)),
    ]
}

fn default_excluded_paths() -> Vec<PathBuf> {
    let mut paths = DEFAULT_EXCLUDED_DIRECTORIES
        .iter()
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    paths.sort();
    paths
}

pub const SCOPE_FIELD_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeField {
    Folders,
    ExcludedItems,
    AllowedExtensions,
    ExcludedExtensions,
    MinimumSize,
    MaximumSize,
}

impl ScopeField {
    pub const ALL: [Self; SCOPE_FIELD_COUNT] = [
        Self::Folders,
        Self::ExcludedItems,
        Self::AllowedExtensions,
        Self::ExcludedExtensions,
        Self::MinimumSize,
        Self::MaximumSize,
    ];

    pub fn from_index(index: i32) -> Option<Self> {
        usize::try_from(index).ok().and_then(|i| Self::ALL.get(i).copied())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderScope {
    #[serde(default)]
    pub included: Vec<PathBuf>,
    #[serde(default)]
    pub referenced: Vec<PathBuf>,
    #[serde(default)]
    pub excluded: Vec<PathBuf>,
}

/// The part of the settings that decides which files a tool looks at
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScopeValues {
    pub folders: FolderScope,
    pub excluded_items: String,
    pub allowed_extensions: String,
    pub excluded_extensions: String,
    pub minimum_file_size: i32,
    pub maximum_file_size: i32,
}

impl Default for ScopeValues {
    /// The factory values every new installation starts with
    fn default() -> Self {
        Self {
            folders: FolderScope {
                included: default_included_paths(),
                referenced: Vec::new(),
                excluded: default_excluded_paths(),
            },
            excluded_items: DEFAULT_EXCLUDED_ITEMS.to_owned(),
            allowed_extensions: String::new(),
            excluded_extensions: String::new(),
            minimum_file_size: DEFAULT_MINIMUM_SIZE_KB,
            maximum_file_size: DEFAULT_MAXIMUM_SIZE_KB,
        }
    }
}

/// A named, global collection of all scan scope values that presets and tools can point to
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSet {
    pub name: String,
    #[serde(flatten)]
    pub values: ScopeValues,
}

/// Values a single tool uses instead of the preset ones; `None` means linked to the preset
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolScopeOverride {
    /// Scan scope set used instead of the one of the preset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folders: Option<FolderScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excluded_items: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed_extensions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excluded_extensions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_file_size: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum_file_size: Option<i32>,
}

impl ToolScopeOverride {
    pub const fn is_own(&self, field: ScopeField) -> bool {
        match field {
            ScopeField::Folders => self.folders.is_some(),
            ScopeField::ExcludedItems => self.excluded_items.is_some(),
            ScopeField::AllowedExtensions => self.allowed_extensions.is_some(),
            ScopeField::ExcludedExtensions => self.excluded_extensions.is_some(),
            ScopeField::MinimumSize => self.minimum_file_size.is_some(),
            ScopeField::MaximumSize => self.maximum_file_size.is_some(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn link(&mut self, field: ScopeField) {
        match field {
            ScopeField::Folders => self.folders = None,
            ScopeField::ExcludedItems => self.excluded_items = None,
            ScopeField::AllowedExtensions => self.allowed_extensions = None,
            ScopeField::ExcludedExtensions => self.excluded_extensions = None,
            ScopeField::MinimumSize => self.minimum_file_size = None,
            ScopeField::MaximumSize => self.maximum_file_size = None,
        }
    }

    /// Makes the field own, starting from `values`
    pub fn make_own(&mut self, field: ScopeField, values: &ScopeValues) {
        match field {
            ScopeField::Folders => self.folders = Some(values.folders.clone()),
            ScopeField::ExcludedItems => self.excluded_items = Some(values.excluded_items.clone()),
            ScopeField::AllowedExtensions => self.allowed_extensions = Some(values.allowed_extensions.clone()),
            ScopeField::ExcludedExtensions => self.excluded_extensions = Some(values.excluded_extensions.clone()),
            ScopeField::MinimumSize => self.minimum_file_size = Some(values.minimum_file_size),
            ScopeField::MaximumSize => self.maximum_file_size = Some(values.maximum_file_size),
        }
    }

    /// True when `other` holds the same state of the field: linked in both or the same own value
    pub fn field_matches(&self, other: &Self, field: ScopeField) -> bool {
        match field {
            ScopeField::Folders => self.folders == other.folders,
            ScopeField::ExcludedItems => self.excluded_items == other.excluded_items,
            ScopeField::AllowedExtensions => self.allowed_extensions == other.allowed_extensions,
            ScopeField::ExcludedExtensions => self.excluded_extensions == other.excluded_extensions,
            ScopeField::MinimumSize => self.minimum_file_size == other.minimum_file_size,
            ScopeField::MaximumSize => self.maximum_file_size == other.maximum_file_size,
        }
    }
}

impl ScopeValues {
    /// The values a tool really uses: the preset ones with its own values on top
    pub fn with_override(&self, tool: &ToolScopeOverride) -> Self {
        Self {
            folders: tool.folders.clone().unwrap_or_else(|| self.folders.clone()),
            excluded_items: tool
                .excluded_items
                .clone()
                .unwrap_or_else(|| self.excluded_items.clone()),
            allowed_extensions: tool
                .allowed_extensions
                .clone()
                .unwrap_or_else(|| self.allowed_extensions.clone()),
            excluded_extensions: tool
                .excluded_extensions
                .clone()
                .unwrap_or_else(|| self.excluded_extensions.clone()),
            minimum_file_size: tool.minimum_file_size.unwrap_or(self.minimum_file_size),
            maximum_file_size: tool.maximum_file_size.unwrap_or(self.maximum_file_size),
        }
    }

    pub fn same_field(&self, other: &Self, field: ScopeField) -> bool {
        match field {
            ScopeField::Folders => self.folders == other.folders,
            ScopeField::ExcludedItems => self.excluded_items == other.excluded_items,
            ScopeField::AllowedExtensions => self.allowed_extensions == other.allowed_extensions,
            ScopeField::ExcludedExtensions => self.excluded_extensions == other.excluded_extensions,
            ScopeField::MinimumSize => self.minimum_file_size == other.minimum_file_size,
            ScopeField::MaximumSize => self.maximum_file_size == other.maximum_file_size,
        }
    }

    /// Overwrites a single field with the one from `from`
    pub fn copy_field_from(&mut self, field: ScopeField, from: &Self) {
        self.copy_field(field, from);
    }

    /// Stores what the user edited for a tool: own fields go to the override, linked ones to the preset
    pub fn absorb_edited(&mut self, tool: &mut ToolScopeOverride, edited: &Self) {
        for field in ScopeField::ALL {
            if tool.is_own(field) {
                tool.make_own(field, edited);
            } else {
                self.copy_field(field, edited);
            }
        }
    }

    fn copy_field(&mut self, field: ScopeField, from: &Self) {
        match field {
            ScopeField::Folders => self.folders = from.folders.clone(),
            ScopeField::ExcludedItems => self.excluded_items = from.excluded_items.clone(),
            ScopeField::AllowedExtensions => self.allowed_extensions = from.allowed_extensions.clone(),
            ScopeField::ExcludedExtensions => self.excluded_extensions = from.excluded_extensions.clone(),
            ScopeField::MinimumSize => self.minimum_file_size = from.minimum_file_size,
            ScopeField::MaximumSize => self.maximum_file_size = from.maximum_file_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset() -> ScopeValues {
        ScopeValues {
            folders: FolderScope {
                included: vec![PathBuf::from("/a")],
                ..FolderScope::default()
            },
            excluded_items: "*/.git/*".into(),
            allowed_extensions: "jpg".into(),
            excluded_extensions: String::new(),
            minimum_file_size: 16,
            maximum_file_size: i32::MAX,
        }
    }

    #[test]
    fn linked_tool_uses_preset_values() {
        assert_eq!(preset().with_override(&ToolScopeOverride::default()), preset());
    }

    #[test]
    fn own_field_replaces_only_that_field() {
        let mut tool = ToolScopeOverride::default();
        tool.make_own(ScopeField::MinimumSize, &preset());
        tool.minimum_file_size = Some(1);
        let effective = preset().with_override(&tool);
        assert_eq!(effective.minimum_file_size, 1);
        assert_eq!(effective.allowed_extensions, "jpg");
        assert!(tool.is_own(ScopeField::MinimumSize));
        assert!(!tool.is_own(ScopeField::AllowedExtensions));
    }

    #[test]
    fn edit_goes_to_override_when_own_and_to_preset_when_linked() {
        let mut base = preset();
        let mut tool = ToolScopeOverride::default();
        tool.make_own(ScopeField::AllowedExtensions, &base);
        let mut edited = base.with_override(&tool);
        edited.allowed_extensions = "png".into();
        edited.excluded_items = "*/tmp/*".into();
        base.absorb_edited(&mut tool, &edited);
        assert_eq!(tool.allowed_extensions.as_deref(), Some("png"));
        assert_eq!(base.allowed_extensions, "jpg");
        assert_eq!(base.excluded_items, "*/tmp/*");
    }

    #[test]
    fn linking_a_field_drops_its_own_value() {
        let mut tool = ToolScopeOverride::default();
        for field in ScopeField::ALL {
            tool.make_own(field, &preset());
        }
        tool.link(ScopeField::Folders);
        assert!(!tool.is_own(ScopeField::Folders));
        assert_eq!(
            ScopeField::ALL.iter().filter(|f| tool.is_own(**f)).count(),
            SCOPE_FIELD_COUNT - 1
        );
    }

    #[test]
    fn empty_override_is_not_serialized() {
        assert_eq!(serde_json::to_string(&ToolScopeOverride::default()).unwrap(), "{}");
        assert!(ToolScopeOverride::default().is_empty());
    }
}

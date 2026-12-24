//! The scan scope: the folders, excluded items, extensions and size limits a tool scans, kept in named sets shared by
//! all presets with overrides for single tools, as in Krokiet (`krokiet/src/settings/scope*.rs`).

pub mod folder_text;
pub mod model;
pub mod store;

pub use model::{FolderScope, FolderSet, SCOPE_FIELD_COUNT, ScopeField, ScopeValues, ToolScopeOverride};
pub use store::{FieldState, NewSet, ScopeStore, field_applies, field_state, tool_defaults, tool_key};

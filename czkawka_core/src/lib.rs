// The portal implementation replaces trash::delete on Linux, leaving the dependency unused there
#[cfg(all(feature = "xdg_portal_trash", target_os = "linux"))]
use trash as _;

pub mod common;
pub mod helpers;
pub mod localizer_core;
pub mod tools;

pub use ::file_fixer;

pub mod re_exported {
    pub use image_hasher::{FilterType, HashAlg};
    pub use imagia::{ColorType, Image, decode as decode_image, ops::Filter as ResizeFilter};
}

pub const CZKAWKA_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TOOLS_NUMBER: usize = 14;

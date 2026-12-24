//! The icon and color of a file type in the disk usage list.

use czkawka_core::tools::disk_usage::category::FileCategory;

use super::{Icon, tokens};

pub const fn icon(category: FileCategory) -> Icon {
    match category {
        FileCategory::Folder => Icon::NavFolder,
        FileCategory::Audio => Icon::TypeAudio,
        FileCategory::Video => Icon::TypeVideo,
        FileCategory::Image => Icon::TypeImage,
        FileCategory::Archive => Icon::TypeArchive,
        FileCategory::Document => Icon::TypeDocument,
        FileCategory::Code => Icon::TypeCode,
        FileCategory::DiskImage => Icon::TypeDiskImage,
        FileCategory::Binary => Icon::TypeBinary,
        FileCategory::Other => Icon::TypeOther,
    }
}

pub const fn tint(category: FileCategory) -> &'static str {
    match category {
        FileCategory::Folder => tokens::CATEGORY_FOLDER,
        FileCategory::Audio => tokens::CATEGORY_AUDIO,
        FileCategory::Video => tokens::CATEGORY_VIDEO,
        FileCategory::Image => tokens::CATEGORY_IMAGE,
        FileCategory::Archive => tokens::CATEGORY_ARCHIVE,
        FileCategory::Document => tokens::CATEGORY_DOCUMENT,
        FileCategory::Code => tokens::CATEGORY_CODE,
        FileCategory::DiskImage => tokens::CATEGORY_DISK_IMAGE,
        FileCategory::Binary => tokens::CATEGORY_BINARY,
        FileCategory::Other => tokens::CATEGORY_OTHER,
    }
}

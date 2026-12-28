pub mod bad_extensions;
pub mod bad_names;
pub mod big_file;
#[cfg(all(test, unix))]
mod broken_encoding_tests;
pub mod broken_files;
pub mod disk_usage;
pub mod duplicate;
pub mod empty_files;
pub mod empty_folder;
pub mod exif_remover;
pub mod file_search;
pub mod invalid_symlinks;
pub mod same_music;
pub mod similar_images;
pub mod similar_videos;
pub mod temporary;
pub mod video_optimizer;

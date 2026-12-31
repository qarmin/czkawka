use std::{
    num::NonZeroUsize,
    sync::{Arc, atomic::AtomicBool},
};

use log::{error, warn};
use rayon::prelude::*;

use crate::{
    common::{
        disk_order::{DiskOrderConfig, DiskOrderLoader, FileContents, LoadedItem, StartError},
        image::{MAXIMUM_IMAGE_FILE_SIZE, load_image_from_bytes, load_image_from_path},
        progress_stop_handler::{ProgressThreadHandler, check_if_stop_received},
    },
    flc,
    tools::similar_images::{ImagesEntry, SimilarImages},
};

impl SimilarImages {
    /// Same results as `hash_images_in_parallel`, but files are read in on-disk order by `lanes` readers.
    /// Errs, with a user-facing message, if the loader delivered fewer files than requested.
    pub(super) fn hash_images_in_disk_order(
        &self,
        files: Vec<ImagesEntry>,
        lanes: NonZeroUsize,
        stop_flag: &Arc<AtomicBool>,
        progress_handler: &ProgressThreadHandler,
    ) -> Result<(Vec<ImagesEntry>, Vec<String>), String> {
        let expected = files.len();
        let config = DiskOrderConfig::new(lanes, MAXIMUM_IMAGE_FILE_SIZE);
        let loader = match DiskOrderLoader::start(files, config, stop_flag) {
            Ok(loader) => loader,
            Err(StartError { mut items, error }) => {
                warn!("Disk-order loading unavailable ({error}), falling back to parallel reads");
                sort_like_default_path(&mut items);
                return Ok(self.hash_images_in_parallel(items, stop_flag, progress_handler));
            }
        };
        let (mut entries, mut errors): (Vec<ImagesEntry>, Vec<String>) = loader
            .iter()
            .par_bridge()
            .map(|loaded| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }
                let size = loaded.item.size;
                let res = self.collect_loaded_image_file_entry(loaded);
                progress_handler.increase_items(1);
                progress_handler.increase_size(size);
                Some(res)
            })
            .while_some()
            .partition_map(|res| match res {
                Ok(entry) => itertools::Either::Left(entry),
                Err(err) => itertools::Either::Right(err),
            });
        drop(loader);

        let processed = entries.len() + errors.len();
        if processed != expected && !check_if_stop_received(stop_flag) {
            error!("Disk-order loading processed {processed} of {expected} images");
            return Err(flc!(
                "core_disk_order_incomplete",
                processed = processed,
                expected = expected
            ));
        }
        // Grouping depends on input order, so match the order of the default parallel path.
        sort_like_default_path(&mut entries);
        errors.sort_unstable();
        Ok((entries, errors))
    }

    fn collect_loaded_image_file_entry(&self, loaded: LoadedItem<ImagesEntry>) -> Result<ImagesEntry, String> {
        let LoadedItem {
            item: file_entry,
            contents,
        } = loaded;
        let path = file_entry.path.to_string_lossy();
        let img = match contents {
            FileContents::Loaded(bytes) => load_image_from_bytes(&path, &bytes)?.image,
            FileContents::Skipped => load_image_from_path(&path, None)?.image,
            FileContents::Failed(e) => {
                return Err(flc!("core_image_open_failed", path = path, reason = e.to_string()));
            }
        };
        Ok(self.hash_decoded_image(file_entry, &img))
    }
}

/// The default path iterates a `BTreeMap` keyed by the lossy path string.
fn sort_like_default_path(entries: &mut [ImagesEntry]) {
    entries.sort_by_cached_key(|entry| entry.path.to_string_lossy().into_owned());
}

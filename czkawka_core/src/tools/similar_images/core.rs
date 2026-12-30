use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    mem,
    num::NonZeroUsize,
    panic,
    sync::{Arc, atomic::AtomicBool},
};

use crossbeam_channel::Sender;
use image_hasher::{FilterType, HashAlg, HasherConfig};
use indexmap::{IndexMap, IndexSet};
use log::{debug, error};
use rayon::prelude::*;

use crate::{
    common::{
        bk_tree::BKTree,
        cache::{
            CACHE_IMAGE_VERSION, load_and_split_cache_generalized_by_path, save_and_connect_cache_generalized_by_path,
        },
        dir_traversal::{DirTraversalBuilder, DirTraversalResult, inode, take_1_per_inode},
        disk_order::MAX_LANES,
        image::load_image_from_path,
        model::{ToolType, WorkContinueStatus},
        progress_data::{ProgressData, SimilarImagesStage, ToolStage},
        progress_stop_handler::{ProgressThreadHandler, check_if_stop_received, prepare_thread_handler_common},
        scope_timer::ScopeTimer,
        tool_data::{CommonData, CommonToolData},
    },
    flc,
    tools::similar_images::{
        GeometricInvariance, Hamming, ImHash, ImagesEntry, SIMILAR_VALUES, SimilarImages, SimilarImagesParameters,
        SimilarityPreset,
    },
};

impl SimilarImages {
    pub fn new(params: SimilarImagesParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::SimilarImages),
            information: Default::default(),
            bktree: BKTree::new(Hamming),
            similar_vectors: Vec::new(),
            similar_referenced_vectors: Vec::new(),
            params,
            images_to_check: Default::default(),
            image_hashes: Default::default(),
            disk_order_lanes: 0,
        }
    }

    /// Reads files in on-disk order with `lanes` sequential readers (HDD optimization); 0 disables it.
    pub fn set_disk_order_lanes(&mut self, lanes: usize) {
        self.disk_order_lanes = lanes.min(MAX_LANES);
    }

    pub(crate) fn check_for_similar_images(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("check_for_similar_images");
        let result = DirTraversalBuilder::new()
            .group_by(inode)
            .stop_flag(stop_flag)
            .progress_sender(progress_sender)
            .common_data(&self.common_data)
            .build()
            .run();

        match result {
            DirTraversalResult::SuccessFiles {
                grouped_file_entries,
                warnings,
            } => {
                self.common_data.text_messages.warnings.extend(warnings);

                let progress_handler = prepare_thread_handler_common(
                    progress_sender,
                    ToolStage::SimilarImages(SimilarImagesStage::HidingHardLinks),
                    grouped_file_entries.len(),
                    0,
                );
                let hide_hard_links = self.get_hide_hard_links();
                self.images_to_check = grouped_file_entries
                    .into_par_iter()
                    .map(|(inode, fes)| {
                        if check_if_stop_received(stop_flag) {
                            return None;
                        }
                        progress_handler.increase_items(1);
                        Some((inode, fes))
                    })
                    .while_some()
                    .flat_map(if hide_hard_links {
                        take_1_per_inode
                    } else {
                        |(_, fes)| fes
                    })
                    .map(|fe| {
                        let fe_str = fe.path.to_string_lossy().to_string();
                        let image_entry = fe.into_images_entry();

                        (fe_str, image_entry)
                    })
                    .collect();

                progress_handler.join_thread();

                if check_if_stop_received(stop_flag) {
                    return WorkContinueStatus::Stop;
                }

                self.information.initial_found_files = self.images_to_check.len();

                debug!("check_files - Found {} image files.", self.images_to_check.len());
                WorkContinueStatus::Continue
            }

            DirTraversalResult::Stopped => WorkContinueStatus::Stop,
        }
    }

    fn hash_images_load_cache(
        &mut self,
    ) -> (
        BTreeMap<String, ImagesEntry>,
        BTreeMap<String, ImagesEntry>,
        BTreeMap<String, ImagesEntry>,
    ) {
        let _timer = ScopeTimer::debug("hash_images_load_cache");
        load_and_split_cache_generalized_by_path(
            &get_similar_images_cache_file(
                self.get_params().hash_size,
                self.get_params().hash_alg,
                self.get_params().image_filter,
                self.get_params().geometric_invariance,
            ),
            mem::take(&mut self.images_to_check),
            self,
        )
    }

    fn save_to_cache(&mut self, vec_file_entry: &[ImagesEntry], loaded_hash_map: BTreeMap<String, ImagesEntry>) {
        let _timer = ScopeTimer::debug("save_to_cache");
        save_and_connect_cache_generalized_by_path(
            &get_similar_images_cache_file(
                self.get_params().hash_size,
                self.get_params().hash_alg,
                self.get_params().image_filter,
                self.get_params().geometric_invariance,
            ),
            vec_file_entry,
            loaded_hash_map,
            self,
        );
    }

    pub(crate) fn hash_images(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("hash_images");
        if self.images_to_check.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let (loaded_hash_map, records_already_cached, non_cached_files_to_check) = self.hash_images_load_cache();

        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::SimilarImages(SimilarImagesStage::CalculatingHashes),
            non_cached_files_to_check.len(),
            non_cached_files_to_check.values().map(|entry| entry.size).sum(),
        );

        debug!("hash_images - start hashing images");
        let files: Vec<ImagesEntry> = non_cached_files_to_check.into_values().collect();
        let (mut vec_file_entry, errors) = match NonZeroUsize::new(self.disk_order_lanes) {
            Some(lanes) => match self.hash_images_in_disk_order(files, lanes, stop_flag, &progress_handler) {
                Ok(results) => results,
                Err(incomplete) => {
                    self.common_data.text_messages.errors.push(incomplete);
                    progress_handler.join_thread();
                    return WorkContinueStatus::Stop;
                }
            },
            None => self.hash_images_in_parallel(files, stop_flag, &progress_handler),
        };

        self.common_data.text_messages.errors.extend(errors);
        debug!("hash_images - end hashing {} images", vec_file_entry.len());

        progress_handler.join_thread();

        vec_file_entry.extend(records_already_cached.into_values());

        self.save_to_cache(&vec_file_entry, loaded_hash_map);

        // All valid entries are used to create bktree used to check for hash similarity
        for file_entry in vec_file_entry {
            self.add_hashes_to_map(file_entry);
        }

        // Break if stop was clicked after saving to cache
        if check_if_stop_received(stop_flag) {
            return WorkContinueStatus::Stop;
        }

        WorkContinueStatus::Continue
    }

    pub(super) fn hash_images_in_parallel(
        &self,
        files: Vec<ImagesEntry>,
        stop_flag: &Arc<AtomicBool>,
        progress_handler: &ProgressThreadHandler,
    ) -> (Vec<ImagesEntry>, Vec<String>) {
        files
            .into_par_iter()
            .map(|file_entry| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }
                let size = file_entry.size;
                let res = self.collect_image_file_entry(file_entry);
                progress_handler.increase_items(1);
                progress_handler.increase_size(size);

                Some(res)
            })
            .while_some()
            .partition_map(|res| match res {
                Ok(entry) => itertools::Either::Left(entry),
                Err(err) => itertools::Either::Right(err),
            })
    }

    fn collect_image_file_entry(&self, file_entry: ImagesEntry) -> Result<ImagesEntry, String> {
        let img = load_image_from_path(&file_entry.path.to_string_lossy(), None)?.image;
        Ok(self.hash_decoded_image(file_entry, &img))
    }

    pub(super) fn hash_decoded_image(&self, mut file_entry: ImagesEntry, img: &imagia::Image) -> ImagesEntry {
        file_entry.width = img.width();
        file_entry.height = img.height();

        let hasher_config = HasherConfig::new()
            .hash_size(self.get_params().hash_size as u32, self.get_params().hash_size as u32)
            .hash_alg(self.get_params().hash_alg)
            .resize_filter(self.get_params().image_filter);
        let hasher = hasher_config.to_hasher();
        file_entry.hashes = self.compute_hashes_for_image(img, &hasher);

        file_entry
    }

    fn add_hashes_to_map(&mut self, mut file_entry: ImagesEntry) {
        let hashes = mem::take(&mut file_entry.hashes);
        if hashes.is_empty() {
            return;
        }
        let entry_for_map = ImagesEntry {
            hashes: Vec::new(),
            ..file_entry
        };

        for hash in hashes {
            if !Self::is_hash_valid(&hash) {
                continue;
            }
            let vec_entry = self.image_hashes.entry(hash).or_default();
            if vec_entry.iter().any(|entry| entry.path == entry_for_map.path) {
                continue;
            }
            vec_entry.push(entry_for_map.clone());
        }
    }

    fn compute_hashes_for_image(&self, image: &imagia::Image, hasher: &image_hasher::Hasher) -> Vec<ImHash> {
        let mut hashes: BTreeSet<ImHash> = BTreeSet::new();
        let mut push_hash = |img: &imagia::Image| {
            let hash = hasher.hash_image(img);
            hashes.insert(hash.as_bytes().to_vec());
        };

        push_hash(image);

        match self.get_params().geometric_invariance {
            GeometricInvariance::Off => {}
            GeometricInvariance::MirrorFlip => {
                push_hash(&image.flip_horizontal());
                push_hash(&image.flip_vertical());
            }
            GeometricInvariance::MirrorFlipRotate90 => {
                let flipped = image.flip_horizontal();
                let flipped_rotate90 = flipped.rotate90();
                let flipped_rotate270 = flipped.rotate270();

                push_hash(&flipped);
                push_hash(&image.flip_vertical());
                push_hash(&image.rotate90());
                push_hash(&image.rotate180());
                push_hash(&image.rotate270());
                push_hash(&flipped_rotate90);
                push_hash(&flipped_rotate270);
            }
        }

        hashes.into_iter().collect()
    }

    fn is_hash_valid(hash: &ImHash) -> bool {
        !(hash.is_empty() || hash.iter().all(|e| *e == 0) || hash.iter().all(|e| *e == 255))
    }

    // Split hashes at 2 parts, base hashes and hashes to compare, 3 argument is set of hashes with multiple images
    fn split_hashes(
        &mut self,
        all_hashed_images: &IndexMap<ImHash, Vec<ImagesEntry>>,
    ) -> (Vec<ImHash>, IndexSet<ImHash>) {
        let _timer = ScopeTimer::debug("split_hashes");
        let mut hashes_with_multiple_images: IndexSet<ImHash> = all_hashed_images
            .iter()
            .filter_map(|(hash, vec_file_entry)| {
                if vec_file_entry.len() >= 2 {
                    return Some(hash.clone());
                }
                None
            })
            .collect();
        let mut base_hashes = Vec::new(); // Initial hashes
        if self.common_data.use_reference_folders {
            let mut files_from_referenced_folders: IndexMap<ImHash, Vec<ImagesEntry>> = IndexMap::new();
            let mut normal_files: IndexMap<ImHash, Vec<ImagesEntry>> = IndexMap::new();

            all_hashed_images.iter().for_each(|(hash, vec_file_entry)| {
                for file_entry in vec_file_entry {
                    if self
                        .common_data
                        .directories
                        .is_in_referenced_directory(&file_entry.path)
                    {
                        files_from_referenced_folders.entry(hash.clone()).or_default();
                    } else {
                        normal_files.entry(hash.clone()).or_default();
                    }
                }
            });

            // A group master must contain a reference file, so working-only copies have to stay matchable as children
            hashes_with_multiple_images.retain(|hash| files_from_referenced_folders.contains_key(hash));

            for hash in normal_files.into_keys() {
                self.bktree.add(hash);
            }

            for hash in files_from_referenced_folders.into_keys() {
                base_hashes.push(hash);
            }
        } else {
            for original_hash in all_hashed_images.keys() {
                self.bktree.add(original_hash.clone());
            }
            base_hashes = all_hashed_images.keys().cloned().collect::<Vec<_>>();
        }
        (base_hashes, hashes_with_multiple_images)
    }

    fn collect_hash_compare_result(
        hashes_parents: IndexMap<ImHash, u32>,
        hashes_with_multiple_images: &IndexSet<ImHash>,
        all_hashed_images: &IndexMap<ImHash, Vec<ImagesEntry>>,
        collected_similar_images: &mut IndexMap<ImHash, Vec<ImagesEntry>>,
        hashes_similarity: IndexMap<ImHash, (ImHash, u32)>,
    ) {
        let _timer = ScopeTimer::debug("collect_hash_compare_result");
        // Collecting results to vector
        for (parent_hash, child_number) in hashes_parents {
            // If hash contains other hasher OR multiple images are available for checked hash
            if child_number > 0 || hashes_with_multiple_images.contains(&parent_hash) {
                let vec_fe = all_hashed_images[&parent_hash].clone();
                collected_similar_images.insert(parent_hash, vec_fe);
            }
        }

        for (child_hash, (parent_hash, similarity)) in hashes_similarity {
            let mut vec_fe = all_hashed_images[&child_hash].clone();
            for fe in &mut vec_fe {
                fe.difference = similarity;
            }
            collected_similar_images
                .get_mut(&parent_hash)
                .expect("Cannot find parent hash - this should be added in previous step")
                .append(&mut vec_fe);
        }
    }

    fn compare_hashes_with_non_zero_tolerance(
        &mut self,
        all_hashed_images: &IndexMap<ImHash, Vec<ImagesEntry>>,
        collected_similar_images: &mut IndexMap<ImHash, Vec<ImagesEntry>>,
        progress_sender: Option<&Sender<ProgressData>>,
        stop_flag: &Arc<AtomicBool>,
        tolerance: u32,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("compare_hashes_with_non_zero_tolerance");
        // Don't use hashes with multiple images in bktree, because they will always be master of group and cannot be find by other hashes
        let (base_hashes, hashes_with_multiple_images) = self.split_hashes(all_hashed_images);

        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::SimilarImages(SimilarImagesStage::ComparingHashes),
            base_hashes.len(),
            0,
        );

        let mut hashes_parents: IndexMap<ImHash, u32> = Default::default(); // Hashes used as parent (hash, children_number_of_hash)
        let mut hashes_similarity: IndexMap<ImHash, (ImHash, u32)> = Default::default(); // Hashes used as child, (parent_hash, similarity)

        // Check them in chunks, to decrease number of used memory
        // Without chunks, every single hash would be compared to every other hash and generate really big amount of results
        // With chunks we can save results to variables and later use such variables, to skip ones with too big difference
        // Not really helpful, when not finding almost any duplicates, but with bigger amount of them, this should help a lot
        let base_hashes_chunks = base_hashes.chunks(1000);
        for chunk in base_hashes_chunks {
            let partial_results = chunk
                .into_par_iter()
                .map(|hash_to_check| {
                    progress_handler.increase_items(1);

                    if check_if_stop_received(stop_flag) {
                        return None;
                    }
                    let mut found_items = self
                        .bktree
                        .find(hash_to_check, tolerance)
                        .filter(|(similarity, compared_hash)| {
                            *similarity != 0
                                && !hashes_parents.contains_key(*compared_hash)
                                && !hashes_with_multiple_images.contains(*compared_hash)
                        })
                        .filter(|(similarity, compared_hash)| {
                            if let Some((_, other_similarity_with_parent)) = hashes_similarity.get(*compared_hash) {
                                // If current hash is more similar to other hash than to current parent hash, then skip check earlier
                                // Because there is no way to be more similar to other hash than to current parent hash
                                if *similarity >= *other_similarity_with_parent {
                                    return false;
                                }
                            }
                            true
                        })
                        .collect::<Vec<_>>();

                    // Sort by tolerance
                    found_items.sort_unstable_by_key(|f| f.0);
                    Some((hash_to_check, found_items))
                })
                .while_some()
                // TODO - this filter move to into_par_iter above
                .filter(|(original_hash, vec_similar_hashes)| {
                    !vec_similar_hashes.is_empty() || hashes_with_multiple_images.contains(*original_hash)
                })
                .collect::<Vec<_>>();

            if check_if_stop_received(stop_flag) {
                progress_handler.join_thread();
                return WorkContinueStatus::Stop;
            }

            Self::connect_results_simplified(
                partial_results,
                &mut hashes_parents,
                &mut hashes_similarity,
                &hashes_with_multiple_images,
            );
        }
        // To avoid situations in simplified connector we don't add such hashes to results
        for multiple_image_hash in &hashes_with_multiple_images {
            if !hashes_parents.contains_key(multiple_image_hash) {
                hashes_parents.insert(multiple_image_hash.clone(), 0);
            }
        }

        progress_handler.join_thread();

        check_for_duplicated_things(
            self.get_params().geometric_invariance,
            &hashes_parents,
            &hashes_similarity,
            all_hashed_images,
            "post-grouping",
        );
        Self::collect_hash_compare_result(
            hashes_parents,
            &hashes_with_multiple_images,
            all_hashed_images,
            collected_similar_images,
            hashes_similarity,
        );

        WorkContinueStatus::Continue
    }

    fn connect_results_simplified<'a>(
        partial_results: Vec<(&'a ImHash, Vec<(u32, &'a ImHash)>)>,
        hashes_parents: &mut IndexMap<ImHash, u32>,
        hashes_similarity: &mut IndexMap<ImHash, (ImHash, u32)>,
        hashes_with_multiple_images: &IndexSet<ImHash>,
    ) {
        // To simplify later logic, we sort all results by similarity
        // To be able to do this, we need to flatten structure, which will increase memory usage a bit, but should improve a little logic(algorithm is a little broken and works better with sorted data)
        // There can be hashes with multiple similar images, without any similar hashes, so we need to keep them too and add to final results without even checking for parents etc.
        let mut flattened_partial_results: Vec<(&'a ImHash, (u32, &'a ImHash))> = partial_results
            .into_iter()
            .filter_map(|(parent, similar)| {
                if similar.is_empty() {
                    assert!(hashes_with_multiple_images.contains(parent)); // We expect, that only hashes with multiple images can have no similar hashes
                    assert!(!hashes_parents.contains_key(parent)); // We expect, that this hash is not already in parents list - this would be strange, because it have no similar hashes
                    None
                } else {
                    Some(similar.into_iter().map(move |sim| (parent, sim)))
                }
            })
            .flatten()
            .collect::<Vec<_>>();

        flattened_partial_results.sort_by_key(|(_parent, (similarity, _compared_hash))| *similarity);

        // Original hash means, that we check this hash and we can easily find this hash a new parent
        // Compared hash cannot be changed if it is already parent to different hash, because it would be too complex to handle this properly
        for (original_hash, (similarity, compared_hash)) in flattened_partial_results {
            // If compared hash already is parent to different hash, skip it
            // This may be not optimal, because we may miss better parent for such hash, but I have no idea how to properly reparent it
            // This would be hard, because we would need to track all similar hashes for reparented childrens, to find them better parents
            if hashes_parents.contains_key(compared_hash) {
                continue;
            }

            let compared_hash_parent =
                if let Some((other_parent_hash, other_similarity)) = hashes_similarity.get(compared_hash) {
                    if *other_similarity > similarity {
                        Some(other_parent_hash.clone())
                    } else {
                        // Have parent, but with lower similarity, so skipping this one
                        continue;
                    }
                } else {
                    None
                };

            // If current checked hash, have parent, first we must check if similarity between them is lower than checked item
            if let Some((current_parent_hash, current_similarity_with_parent)) = hashes_similarity.get(original_hash) {
                if *current_similarity_with_parent <= similarity {
                    // Have more similar parent, so skip this one
                    continue;
                }

                let children_count = hashes_parents
                    .get_mut(current_parent_hash)
                    .expect("Cannot find parent hash");
                *children_count -= 1;
                let left_any_children = *children_count != 0;

                // We can remove entirely previous parent from hashes_parents if it will not have any other children
                // Of course, only if hash applies to single image, because hashes with multiple images must stay in parents list
                if !left_any_children && !hashes_with_multiple_images.contains(current_parent_hash) {
                    hashes_parents.swap_remove(current_parent_hash);
                }
                hashes_similarity
                    .swap_remove(original_hash)
                    .expect("This should never fail, because we are iterating over this hash");

                let parent = hashes_parents.insert((*original_hash).clone(), 1);
                assert!(parent.is_none(), "Parent hash should not exist here");
            } else {
                *hashes_parents.entry(original_hash.clone()).or_insert(0) += 1;
            }

            // This overwrites parent hash if there was any
            // or just adds new record if there was no parent
            hashes_similarity.insert(compared_hash.clone(), (original_hash.clone(), similarity));

            if let Some(compared_hash_parent) = compared_hash_parent {
                *hashes_parents
                    .get_mut(&compared_hash_parent)
                    .expect("Cannot find parent hash") -= 1;
            }
        }
    }

    pub(crate) fn find_similar_hashes(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("find_similar_hashes");
        if self.image_hashes.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let tolerance = self.get_params().max_difference;

        // Results
        let mut collected_similar_images: IndexMap<ImHash, Vec<ImagesEntry>> = Default::default();

        let all_hashed_images = mem::take(&mut self.image_hashes);

        // Checking entries with tolerance 0 is really easy and fast, because only entries with same hashes needs to be checked
        if tolerance == 0 {
            for (hash, vec_file_entry) in all_hashed_images {
                if vec_file_entry.len() >= 2 {
                    collected_similar_images.insert(hash, vec_file_entry);
                }
            }
        } else if self.compare_hashes_with_non_zero_tolerance(
            &all_hashed_images,
            &mut collected_similar_images,
            progress_sender,
            stop_flag,
            tolerance,
        ) == WorkContinueStatus::Stop
        {
            return WorkContinueStatus::Stop;
        }

        // Info about hashes is not needed anymore, so we drop this info
        self.similar_vectors = collected_similar_images.into_values().collect();
        self.merge_overlapping_groups();
        Self::verify_duplicated_items(&self.similar_vectors);

        self.exclude_items_with_same_size();
        self.exclude_items_with_same_resolution();

        self.remove_multiple_records_from_reference_folders();

        if self.common_data.use_reference_folders {
            for (_fe, vector) in &self.similar_referenced_vectors {
                self.information.number_of_duplicates += vector.len();
                self.information.number_of_groups += 1;
            }
        } else {
            for vector in &self.similar_vectors {
                self.information.number_of_duplicates += vector.len() - 1;
                self.information.number_of_groups += 1;
            }
        }

        // Clean unused data to save ram
        self.image_hashes = Default::default();
        self.images_to_check = Default::default();
        self.bktree = BKTree::new(Hamming);

        WorkContinueStatus::Continue
    }

    fn exclude_items_with_same_size(&mut self) {
        let _timer = ScopeTimer::debug("exclude_items_with_same_size");
        if self.get_params().exclude_images_with_same_size {
            for vec_file_entry in mem::take(&mut self.similar_vectors) {
                let mut bt_sizes: BTreeSet<u64> = Default::default();
                let mut vec_values = Vec::new();
                for file_entry in vec_file_entry {
                    if bt_sizes.insert(file_entry.size) {
                        vec_values.push(file_entry);
                    }
                }
                if vec_values.len() > 1 {
                    self.similar_vectors.push(vec_values);
                }
            }
        }
    }

    fn exclude_items_with_same_resolution(&mut self) {
        let _timer = ScopeTimer::debug("exclude_items_with_same_resolution");
        if self.get_params().exclude_images_with_same_resolution {
            for vec_file_entry in mem::take(&mut self.similar_vectors) {
                let mut bt_resolutions: BTreeSet<(u32, u32)> = Default::default();
                let mut vec_values = Vec::new();
                for file_entry in vec_file_entry {
                    if bt_resolutions.insert((file_entry.width, file_entry.height)) {
                        vec_values.push(file_entry);
                    }
                }
                if vec_values.len() > 1 {
                    self.similar_vectors.push(vec_values);
                }
            }
        }
    }

    fn merge_overlapping_groups(&mut self) {
        let groups = mem::take(&mut self.similar_vectors);
        if groups.is_empty() {
            return;
        }

        let mut path_to_id: HashMap<String, usize> = HashMap::new();
        let mut entries_by_id: Vec<ImagesEntry> = Vec::new();

        for group in &groups {
            for entry in group {
                let key = entry.path.to_string_lossy().to_string();
                if let Some(id) = path_to_id.get(&key).copied() {
                    if let Some(existing_entry) = entries_by_id.get_mut(id) {
                        existing_entry.difference = existing_entry.difference.min(entry.difference);
                    }
                } else {
                    let id = entries_by_id.len();
                    path_to_id.insert(key, id);
                    entries_by_id.push(entry.clone());
                }
            }
        }

        let mut dsu = DisjointSet::new(entries_by_id.len());
        for group in groups {
            let mut ids = group
                .iter()
                .filter_map(|entry| path_to_id.get(entry.path.to_string_lossy().as_ref()).copied())
                .collect::<Vec<_>>();
            ids.sort_unstable();
            ids.dedup();
            if ids.len() < 2 {
                continue;
            }
            let Some((&base, remaining_ids)) = ids.split_first() else {
                continue;
            };
            for id in remaining_ids {
                dsu.union(base, *id);
            }
        }

        let mut merged: HashMap<usize, Vec<ImagesEntry>> = HashMap::new();
        for (id, entry) in entries_by_id.into_iter().enumerate() {
            if let Some(root) = dsu.find(id) {
                merged.entry(root).or_default().push(entry);
            }
        }

        self.similar_vectors = merged.into_values().filter(|group| group.len() > 1).collect();
    }

    fn remove_multiple_records_from_reference_folders(&mut self) {
        let _timer = ScopeTimer::debug("remove_multiple_records_from_reference_folders");
        if self.common_data.use_reference_folders {
            self.similar_referenced_vectors = self
                .common_data
                .directories
                .filter_reference_folders(mem::take(&mut self.similar_vectors));
        }
    }

    pub(crate) fn verify_duplicated_items(similar_vectors: &[Vec<ImagesEntry>]) {
        if !cfg!(debug_assertions) {
            return;
        }

        let mut all_paths: IndexSet<String> = Default::default();
        let mut found = false;

        for vec_file_entry in similar_vectors {
            if vec_file_entry.is_empty() {
                error!("Found Invalid entries - empty group");
                found = true;
                continue;
            }

            if vec_file_entry.len() == 1 {
                error!("Found singleton group {vec_file_entry:?}");
                found = true;
                continue;
            }

            let mut group_paths: IndexSet<String> = Default::default();
            for entry in vec_file_entry {
                let path_str = entry.path.to_string_lossy().to_string();

                if path_str.is_empty() {
                    error!("Found Invalid entries - entry with empty path in group");
                    found = true;
                    continue;
                }

                if !group_paths.insert(path_str.clone()) {
                    error!("Duplicated path within same group: {path_str}");
                    found = true;
                }

                if !all_paths.insert(path_str.clone()) {
                    error!("Path appears in multiple groups: {path_str}");
                    found = true;
                }
            }
        }

        assert!(
            !found,
            "Found Invalid entries - invariant violations detected - check error log above"
        );
    }
}

struct DisjointSet {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSet {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
            rank: vec![0; size],
        }
    }

    fn find(&mut self, x: usize) -> Option<usize> {
        let mut root = x;
        loop {
            let parent = self.parent.get(root).copied()?;
            if parent == root {
                break;
            }
            root = parent;
        }

        let mut current = x;
        while current != root {
            let parent = self.parent.get(current).copied()?;
            *self.parent.get_mut(current)? = root;
            current = parent;
        }

        Some(root)
    }

    fn union(&mut self, a: usize, b: usize) {
        let Some(mut root_a) = self.find(a) else {
            return;
        };
        let Some(mut root_b) = self.find(b) else {
            return;
        };
        if root_a == root_b {
            return;
        }
        let Some(rank_a) = self.rank.get(root_a).copied() else {
            return;
        };
        let Some(rank_b) = self.rank.get(root_b).copied() else {
            return;
        };
        if rank_a < rank_b {
            std::mem::swap(&mut root_a, &mut root_b);
        }
        let Some(parent_b) = self.parent.get_mut(root_b) else {
            return;
        };
        *parent_b = root_a;
        if rank_a == rank_b
            && let Some(rank_a_mut) = self.rank.get_mut(root_a)
        {
            *rank_a_mut = rank_a.saturating_add(1);
        }
    }
}

#[expect(clippy::indexing_slicing)] // Because hash size is validated before
pub fn get_string_from_similarity(similarity: u32, hash_size: u8) -> String {
    let index_preset = match hash_size {
        8 => 0,
        16 => 1,
        32 => 2,
        64 => 3,
        _ => panic!("Invalid hash size {hash_size} (caller is responsible for validating this)"),
    };

    if similarity == 0 {
        flc!("core_similarity_original")
    } else if similarity <= SIMILAR_VALUES[index_preset][0] {
        flc!("core_similarity_very_high")
    } else if similarity <= SIMILAR_VALUES[index_preset][1] {
        flc!("core_similarity_high")
    } else if similarity <= SIMILAR_VALUES[index_preset][2] {
        flc!("core_similarity_medium")
    } else if similarity <= SIMILAR_VALUES[index_preset][3] {
        flc!("core_similarity_small")
    } else if similarity <= SIMILAR_VALUES[index_preset][4] {
        flc!("core_similarity_very_small")
    } else if similarity <= SIMILAR_VALUES[index_preset][5] {
        flc!("core_similarity_minimal")
    } else {
        panic!(
            "Invalid similarity value {similarity} for hash size {hash_size} (index {index_preset}) (caller is responsible for validating this)"
        );
    }
}

#[expect(clippy::indexing_slicing)] // Because hash size is validated before
pub fn return_similarity_from_similarity_preset(similarity_preset: SimilarityPreset, hash_size: u8) -> u32 {
    let index_preset = match hash_size {
        8 => 0,
        16 => 1,
        32 => 2,
        64 => 3,
        _ => panic!("Invalid hash size {hash_size} (caller is responsible for validating this)"),
    };
    match similarity_preset {
        SimilarityPreset::Original => 0,
        SimilarityPreset::VeryHigh => SIMILAR_VALUES[index_preset][0],
        SimilarityPreset::High => SIMILAR_VALUES[index_preset][1],
        SimilarityPreset::Medium => SIMILAR_VALUES[index_preset][2],
        SimilarityPreset::Small => SIMILAR_VALUES[index_preset][3],
        SimilarityPreset::VerySmall => SIMILAR_VALUES[index_preset][4],
        SimilarityPreset::Minimal => SIMILAR_VALUES[index_preset][5],
        SimilarityPreset::None => panic!("Invalid similarity preset None (caller is responsible for validating this)"),
    }
}

pub(crate) fn convert_filters_to_string(image_filter: FilterType) -> String {
    match image_filter {
        FilterType::Lanczos3 => "Lanczos3",
        FilterType::Nearest => "Nearest",
        FilterType::Triangle => "Triangle",
        FilterType::Gaussian => "Gaussian",
        FilterType::CatmullRom => "CatmullRom",
    }
    .to_string()
}

pub(crate) fn convert_algorithm_to_string(hash_alg: HashAlg) -> String {
    match hash_alg {
        HashAlg::Mean => "Mean",
        HashAlg::Gradient => "Gradient",
        HashAlg::Blockhash => "Blockhash",
        HashAlg::VertGradient => "VertGradient",
        HashAlg::DoubleGradient => "DoubleGradient",
        HashAlg::Median => "Median",
    }
    .to_string()
}

// Verifies internal invariants on the parent/similarity maps:
//   - no hash is a key in both `hashes_parents` and `hashes_similarity`
//   - no file path appears under more than one parent group, nor in both maps
// Holds in both normal and reference-folder modes - in ref-folders mode the
// parent keys are ref-folder hashes and similarity keys are normal-folder hashes,
// so the same invariant applies.
//
// Only valid when geometric invariance is `Off`. With geometric invariance enabled a single
// image contributes multiple hashes (flips/rotations), so the same file path legitimately appears
// under several hashes/groups - the invariant does not hold and the check would false-positive.
fn check_for_duplicated_things(
    geometric_invariance: GeometricInvariance,
    hashes_parents: &IndexMap<ImHash, u32>,
    hashes_similarity: &IndexMap<ImHash, (ImHash, u32)>,
    all_hashed_images: &IndexMap<ImHash, Vec<ImagesEntry>>,
    phase: &str,
) {
    if geometric_invariance != GeometricInvariance::Off {
        return;
    }

    let mut found_broken_thing = false;
    let mut hashmap_hashes: IndexSet<_> = Default::default();
    let mut hashmap_names: IndexSet<_> = Default::default();
    for (hash, number_of_children) in hashes_parents {
        if *number_of_children > 0 {
            if hashmap_hashes.contains(hash) {
                error!(
                    "[{phase}] parent-group hash appears more than once in hashes_parents; images: {:?}",
                    all_hashed_images[hash]
                );
                found_broken_thing = true;
            }
            hashmap_hashes.insert((*hash).clone());

            for i in &all_hashed_images[hash] {
                let name = i.path.to_string_lossy().to_string();
                if hashmap_names.contains(&name) {
                    error!("[{phase}] file path appears in more than one parent group: {name:?}");
                    found_broken_thing = true;
                }
                hashmap_names.insert(name);
            }
        }
    }
    for hash in hashes_similarity.keys() {
        if hashmap_hashes.contains(hash) {
            error!(
                "[{phase}] hash appears in both hashes_parents and hashes_similarity (should be one or the other); images: {:?}",
                all_hashed_images[hash]
            );
            found_broken_thing = true;
        }
        hashmap_hashes.insert((*hash).clone());

        for i in &all_hashed_images[hash] {
            let name = i.path.to_string_lossy().to_string();
            if hashmap_names.contains(&name) {
                error!("[{phase}] file path appears under both a parent group and the similarity map: {name:?}");
                found_broken_thing = true;
            }
            hashmap_names.insert(name);
        }
    }

    assert!(!found_broken_thing);
}

pub fn get_similar_images_cache_file(
    hash_size: u8,
    hash_alg: HashAlg,
    image_filter: FilterType,
    geometric_invariance: GeometricInvariance,
) -> String {
    format!(
        "cache_similar_images_{hash_size}_{}_{}_{}_{}.bin",
        convert_algorithm_to_string(hash_alg),
        convert_filters_to_string(image_filter),
        geometric_invariance.as_cache_tag(),
        CACHE_IMAGE_VERSION,
    )
}

#[cfg(test)]
mod tests {
    use std::{
        path::{Path, PathBuf},
        sync::Arc,
    };

    use image_hasher::{FilterType, HashAlg};
    use indexmap::IndexMap;
    use rand::RngExt;

    use super::*;
    use crate::{
        common::{bk_tree::BKTree, tool_data::CommonData},
        tools::similar_images::{
            GeometricInvariance, Hamming, ImHash, ImagesEntry, SimilarImages, SimilarImagesParameters,
        },
    };

    fn get_default_parameters() -> SimilarImagesParameters {
        SimilarImagesParameters {
            hash_alg: HashAlg::Gradient,
            hash_size: 8,
            max_difference: 0,
            image_filter: FilterType::Lanczos3,
            exclude_images_with_same_size: false,
            exclude_images_with_same_resolution: false,
            geometric_invariance: GeometricInvariance::Off,
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_basic() {
        let mut rng = rand::rng();

        for _ in 0..200 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = rng.random::<u32>() % 40;
            let mut similar_images = SimilarImages::new(parameters);

            let count = rng.random::<u32>() % 2000;
            for i in 0..count {
                let mut entry = vec![1u8; 8];
                for byte in entry.iter_mut().skip(1) {
                    if rng.random::<bool>() {
                        *byte = rng.random::<u8>();
                    }
                }
                add_hashes(
                    &mut similar_images.image_hashes,
                    vec![create_random_file_entry(entry, &format!("file_{i}.txt"))],
                );
            }

            similar_images.find_similar_hashes(&Arc::default(), None);
            SimilarImages::verify_duplicated_items(&similar_images.similar_vectors);
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_large() {
        let mut rng = rand::rng();

        for _ in 0..20 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = rng.random::<u32>() % 20;
            let mut similar_images = SimilarImages::new(parameters);

            let count = 1000 + rng.random::<u32>() % 4000;
            for i in 0..count {
                let hash: Vec<u8> = (0..8).map(|_| rng.random::<u8>()).collect();
                add_hashes(
                    &mut similar_images.image_hashes,
                    vec![create_random_file_entry(hash, &format!("large_{i}.jpg"))],
                );
            }

            similar_images.find_similar_hashes(&Arc::default(), None);
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_tolerance_zero_invariant() {
        let mut rng = rand::rng();

        for _ in 0..200 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut similar_images = SimilarImages::new(parameters);

            let count = rng.random::<u32>() % 500;
            for i in 0..count {
                let hash = vec![rng.random::<u8>() % 4, 0, 0, 0, 0, 0, 0, 0];
                add_hashes(
                    &mut similar_images.image_hashes,
                    vec![create_random_file_entry(hash, &format!("t0_{i}.jpg"))],
                );
            }

            similar_images.find_similar_hashes(&Arc::default(), None);

            for group in similar_images.get_similar_images() {
                let first_hash = &group[0].hashes;
                for entry in group {
                    assert_eq!(
                        &entry.hashes, first_hash,
                        "tolerance-0 group contains entries with different hashes"
                    );
                }
                assert!(group.len() >= 2, "group must have at least 2 entries");
            }
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_reference_folders_invariant() {
        let mut rng = rand::rng();
        let ref_dir = PathBuf::from("/ref/");
        let non_ref_dir = PathBuf::from("/other/");

        for _ in 0..200 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 5 + rng.random::<u32>() % 10;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            similar_images.common_data.directories.reference_directories = vec![ref_dir.clone()];

            let count = rng.random::<u32>() % 300;
            for i in 0..count {
                let hash: Vec<u8> = (0..8).map(|_| rng.random::<u8>() % 8).collect();
                let dir = if rng.random::<bool>() { &ref_dir } else { &non_ref_dir };
                let path = dir.join(format!("img_{i}.jpg")).to_string_lossy().into_owned();
                add_hashes(
                    &mut similar_images.image_hashes,
                    vec![create_random_file_entry(hash, &path)],
                );
            }

            similar_images.find_similar_hashes(&Arc::default(), None);

            for (master, similars) in similar_images.get_similar_images_referenced() {
                assert!(
                    master.path.starts_with(&ref_dir),
                    "master {:?} is not in reference dir",
                    master.path
                );
                for s in similars {
                    assert!(
                        !s.path.starts_with(&ref_dir),
                        "similar {:?} must not be in reference dir",
                        s.path
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_determinism() {
        let mut rng = rand::rng();

        for _ in 0..50 {
            let tolerance = rng.random::<u32>() % 15;
            let count = rng.random::<u32>() % 300;

            let entries: Vec<ImagesEntry> = (0..count)
                .map(|i| {
                    let hash: Vec<u8> = (0..8).map(|_| rng.random::<u8>() % 16).collect();
                    create_random_file_entry(hash, &format!("det_{i}.jpg"))
                })
                .collect();

            let run_once = |entries: &[ImagesEntry]| {
                let mut parameters = get_default_parameters();
                parameters.max_difference = tolerance;
                let mut si = SimilarImages::new(parameters);
                for e in entries {
                    add_hashes(&mut si.image_hashes, vec![e.clone()]);
                }
                si.find_similar_hashes(&Arc::default(), None);
                let mut paths: Vec<Vec<String>> = si
                    .get_similar_images()
                    .iter()
                    .map(|g| {
                        let mut v: Vec<String> = g.iter().map(|e| e.path.to_string_lossy().into_owned()).collect();
                        v.sort();
                        v
                    })
                    .collect();
                paths.sort();
                paths
            };

            let result_a = run_once(&entries);
            let result_b = run_once(&entries);
            assert_eq!(
                result_a, result_b,
                "non-deterministic output for tolerance={tolerance} count={count}"
            );
        }
    }

    #[test]
    #[ignore = "Fuzzer tests"]
    fn test_fuzzer_no_false_negatives_tolerance_zero() {
        let mut rng = rand::rng();

        for _ in 0..200 {
            let hash: Vec<u8> = (0..8).map(|_| rng.random::<u8>()).collect();
            let fe1 = create_random_file_entry(hash.clone(), "a.jpg");
            let fe2 = create_random_file_entry(hash, "b.jpg");

            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut si = SimilarImages::new(parameters);
            add_hashes(&mut si.image_hashes, vec![fe1, fe2]);
            si.find_similar_hashes(&Arc::default(), None);

            let groups = si.get_similar_images();
            assert_eq!(groups.len(), 1, "identical hashes must produce exactly one group");
            assert_eq!(groups[0].len(), 2);
        }
    }

    #[test]
    fn test_compare_no_images() {
        use crate::common::traits::Search;
        for _ in 0..100 {
            let mut similar_images = SimilarImages::new(get_default_parameters());
            similar_images.search(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 0);
        }
    }

    #[test]
    fn test_compare_tolerance_0_normal_mode() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut similar_images = SimilarImages::new(parameters);

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "cde.txt");
            let fe4 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "rrt.txt");
            let fe5 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "bld.txt");

            add_hashes(
                &mut similar_images.image_hashes,
                vec![fe1.clone(), fe2.clone(), fe3.clone(), fe4.clone(), fe5.clone()],
            );

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 2);
            let first_group = similar_images.get_similar_images()[0]
                .iter()
                .map(|e| &e.path)
                .collect::<Vec<_>>();
            let second_group = similar_images.get_similar_images()[1]
                .iter()
                .map(|e| &e.path)
                .collect::<Vec<_>>();
            // Initial order is not guaranteed, so we need to check both options
            if first_group.contains(&&fe1.path) {
                assert_eq!(first_group, vec![&fe1.path, &fe2.path]);
                assert_eq!(second_group, vec![&fe3.path, &fe4.path, &fe5.path]);
            } else {
                assert_eq!(first_group, vec![&fe3.path, &fe4.path, &fe5.path]);
                assert_eq!(second_group, vec![&fe1.path, &fe2.path]);
            }
        }
    }

    #[test]
    fn test_merge_overlapping_groups_merges_transitive_matches_and_keeps_min_difference() {
        let mut similar_images = SimilarImages::new(get_default_parameters());

        let mut fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
        let mut fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "bcd.txt");
        let mut fe2_again = fe2.clone();
        let mut fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 3], "cde.txt");
        fe1.difference = 0;
        fe2.difference = 7;
        fe2_again.difference = 3;
        fe3.difference = 4;

        similar_images.similar_vectors = vec![vec![fe1, fe2], vec![fe2_again, fe3]];

        similar_images.merge_overlapping_groups();

        assert_eq!(similar_images.similar_vectors.len(), 1);
        assert_eq!(similar_images.similar_vectors[0].len(), 3);

        let mut paths = similar_images.similar_vectors[0]
            .iter()
            .map(|entry| entry.path.to_string_lossy().to_string())
            .collect::<Vec<_>>();
        paths.sort();
        assert_eq!(paths, vec!["abc.txt", "bcd.txt", "cde.txt"]);

        let bcd = similar_images.similar_vectors[0]
            .iter()
            .find(|entry| entry.path.as_path() == Path::new("bcd.txt"))
            .expect("bcd.txt should be present in merged group");
        assert_eq!(bcd.difference, 3);
    }

    #[test]
    fn test_verify_duplicated_items_accepts_valid_merged_overlaps() {
        let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
        let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "bcd.txt");

        SimilarImages::verify_duplicated_items(&[vec![fe1, fe2]]);
    }

    #[test]
    #[should_panic(expected = "Found Invalid entries")]
    fn test_verify_duplicated_items_rejects_duplicate_result_paths() {
        let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
        let fe1_again = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "abc.txt");

        SimilarImages::verify_duplicated_items(&[vec![fe1], vec![fe1_again]]);
    }

    #[test]
    fn test_simple_normal_one_group() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 1);
        }
    }

    #[test]
    fn test_2000_hashes() {
        let mut parameters = get_default_parameters();
        parameters.max_difference = 10;
        let mut similar_images = SimilarImages::new(parameters);

        for i in 0..2000 {
            let mut entry = vec![1u8; 8];
            entry[7] = (i as u32 % 256) as u8;
            entry[6] = (i as u32 / 256 % 256) as u8;
            entry[5] = (i as u32 / 256 / 256 % 256) as u8;
            let fe = create_random_file_entry(entry, &format!("file_{i}.txt"));
            add_hashes(&mut similar_images.image_hashes, vec![fe]);
        }

        similar_images.find_similar_hashes(&Arc::default(), None);
        assert!(!similar_images.get_similar_images().is_empty());
    }

    #[test]
    fn test_simple_normal_one_group_extended() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 2;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(false);

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 2], "rrd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 1);
            assert_eq!(similar_images.get_similar_images()[0].len(), 3);
        }
    }

    #[test]
    fn test_simple_normal_one_group_extended2() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 222222;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(false);

            let fe1 = create_random_file_entry(vec![59, 41, 53, 27, 19, 143, 228, 228], "abc.txt");
            let fe2 = create_random_file_entry(vec![57, 41, 60, 155, 51, 173, 204, 228], "bcd.txt");
            let fe3 = create_random_file_entry(vec![28, 222, 206, 192, 203, 157, 25, 24], "rrd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 1);
            assert_eq!(similar_images.get_similar_images()[0].len(), 3);
        }
    }

    #[test]
    fn test_simple_referenced_same_group() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images().len(), 0);
        }
    }

    #[test]
    fn test_simple_referenced_group_extended() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/kk/bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            assert_eq!(similar_images.get_similar_images_referenced().len(), 1);
            assert_eq!(similar_images.get_similar_images_referenced()[0].1.len(), 1);
        }
    }

    #[test]
    fn test_simple_referenced_group_extended2() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 0;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/abc2.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/kk/bcd.txt");
            let fe4 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/kk/bcd2.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3, fe4]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 1);
            assert_eq!(res[0].1.len(), 2);
            assert!(res[0].1.iter().all(|e| e.path.starts_with("/home/kk/")));
        }
    }

    #[test]
    fn test_simple_normal_too_small_similarity() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(false);

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b00001], "abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b00100], "bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b10000], "rrd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images();
            assert!(res.is_empty());
        }
    }

    #[test]
    fn test_simple_normal_union_of_similarity() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 4;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(false);

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0000_0001], "abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0000_1111], "bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0111_1111], "rrd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images();
            assert_eq!(res.len(), 1);
            let mut path = res[0]
                .iter()
                .map(|e| e.path.to_string_lossy().to_string())
                .collect::<Vec<_>>();
            path.sort();
            if res[0].len() == 3 {
                assert_eq!(
                    path,
                    vec!["abc.txt".to_string(), "bcd.txt".to_string(), "rrd.txt".to_string()]
                );
            } else if res[0].len() == 2 {
                assert!(
                    path == vec!["abc.txt".to_string(), "bcd.txt".to_string()]
                        || path == vec!["bcd.txt".to_string(), "rrd.txt".to_string()]
                );
            } else {
                panic!("Invalid number of items");
            }
        }
    }

    #[test]
    fn test_reference_similarity_only_one() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0001], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0011], "/home/kk/bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 1);
            assert_eq!(res[0].1.len(), 1);
            assert_eq!(res[0].0.path, PathBuf::from("/home/rr/abc.txt"));
            assert_eq!(res[0].1[0].path, PathBuf::from("/home/kk/bcd.txt"));
        }
    }

    #[test]
    fn test_reference_too_small_similarity() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0001], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0010], "/home/kk/bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 0);
        }
    }

    #[test]
    fn test_reference_minimal() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0001], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0011], "/home/kk/bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0100], "/home/kk/bcd2.txt");
            let fe4 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b1100], "/home/rr/krkr.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2, fe3, fe4]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 2);
            assert_eq!(res[0].1.len(), 1);
            assert_eq!(res[1].1.len(), 1);
            #[allow(clippy::allow_attributes)]
            #[allow(clippy::cmp_owned)] // Bug in nightly versions of clippy
            if res[0].1[0].path == PathBuf::from("/home/kk/bcd.txt") {
                assert_eq!(res[0].0.path, PathBuf::from("/home/rr/abc.txt"));
                assert_eq!(res[1].0.path, PathBuf::from("/home/rr/krkr.txt"));
            } else if res[0].1[0].path == PathBuf::from("/home/kk/bcd2.txt") {
                assert_eq!(res[0].0.path, PathBuf::from("/home/rr/krkr.txt"));
                assert_eq!(res[1].0.path, PathBuf::from("/home/rr/abc.txt"));
            }
        }
    }

    #[test]
    fn test_reference_same() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 1;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 1], "/home/kk/bcd.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe1, fe2]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 1);
            assert_eq!(res[0].1.len(), 1);
        }
    }

    #[test]
    fn test_reference_matches_near_hash_held_by_two_working_files() {
        let mut parameters = get_default_parameters();
        parameters.max_difference = 3;
        let mut similar_images = SimilarImages::new(parameters);
        similar_images.set_use_reference_folders(true);
        similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

        let reference = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0001], "/home/rr/master.txt");
        let edit = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0011], "/home/kk/edit.txt");
        let edit_copy = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0011], "/home/kk/edit_copy.txt");
        add_hashes(&mut similar_images.image_hashes, vec![reference, edit, edit_copy]);

        similar_images.find_similar_hashes(&Arc::default(), None);
        let res = similar_images.get_similar_images_referenced();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].0.path, PathBuf::from("/home/rr/master.txt"));
        assert_eq!(res[0].1.len(), 2);
    }

    #[test]
    fn test_reference_union() {
        for _ in 0..100 {
            let mut parameters = get_default_parameters();
            parameters.max_difference = 10;
            let mut similar_images = SimilarImages::new(parameters);
            similar_images.set_use_reference_folders(true);
            // Not using special method, because it validates if path exists
            similar_images.common_data.directories.reference_directories = vec![PathBuf::from("/home/rr/")];

            let fe0 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b1000], "/home/rr/abc2.txt");
            let fe1 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0001], "/home/rr/abc.txt");
            let fe2 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b1110], "/home/kk/bcd.txt");
            let fe3 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b0100], "/home/kk/bcd2.txt");
            let fe4 = create_random_file_entry(vec![1, 1, 1, 1, 1, 1, 1, 0b1100], "/home/rr/krkr.txt");

            add_hashes(&mut similar_images.image_hashes, vec![fe0, fe1, fe2, fe3, fe4]);

            similar_images.find_similar_hashes(&Arc::default(), None);
            let res = similar_images.get_similar_images_referenced();
            assert_eq!(res.len(), 1);
            assert_eq!(res[0].1.len(), 2);
            assert_eq!(res[0].0.path, PathBuf::from("/home/rr/krkr.txt"));
        }
    }

    #[test]
    fn test_tolerance() {
        // This test not really tests anything, but shows that current hamming distance works
        // in bits instead of bytes
        // I tried to make it work in bytes, but it was terrible, so Hamming should be really Ok

        let fe1 = vec![1, 1, 1, 1, 1, 1, 1, 1];
        let fe2 = vec![1, 1, 1, 1, 1, 1, 1, 2];
        let mut bktree = BKTree::new(Hamming);
        bktree.add(fe1);
        let (similarity, _hash) = bktree.find(&fe2, 100).next().expect("No similar images found");
        assert_eq!(similarity, 2);

        let fe1 = vec![1, 1, 1, 1, 1, 1, 1, 1];
        let fe2 = vec![1, 1, 1, 1, 1, 1, 1, 3];
        let mut bktree = BKTree::new(Hamming);
        bktree.add(fe1);
        let (similarity, _hash) = bktree.find(&fe2, 100).next().expect("No similar images found");
        assert_eq!(similarity, 1);

        let fe1 = vec![1, 1, 1, 1, 1, 1, 1, 0b0000_0000];
        let fe2 = vec![1, 1, 1, 1, 1, 1, 1, 0b0000_1000];
        let mut bktree = BKTree::new(Hamming);
        bktree.add(fe1);
        let (similarity, _hash) = bktree.find(&fe2, 100).next().expect("No similar images found");
        assert_eq!(similarity, 1);
    }

    // Expected values were produced with the original bk-tree crate, so they guard against grouping regressions
    #[test]
    fn test_grouping_of_clustered_hashes_matches_reference_values() {
        use rand::{SeedableRng, rngs::StdRng};

        let cases = [
            (8usize, 3u32, 1u64, (796usize, 2265usize, 2747u64)),
            (8, 8, 2, (893, 2781, 9490)),
            (32, 5, 3, (768, 2199, 4534)),
            (32, 20, 4, (847, 2671, 23509)),
            (128, 10, 5, (772, 2309, 9717)),
        ];
        for (byte_size, tolerance, seed, expected) in cases {
            let mut rng = StdRng::seed_from_u64(seed);
            let mut parameters = get_default_parameters();
            parameters.max_difference = tolerance;
            let mut similar_images = SimilarImages::new(parameters);
            let mut file_number = 0;
            while file_number < 4000 {
                let base: Vec<u8> = (0..byte_size).map(|_| rng.random_range(0..4u8) * 0x55).collect();
                for _ in 0..rng.random_range(1..6) {
                    let mut hash = base.clone();
                    for _ in 0..rng.random_range(0..(tolerance as usize + 2)) {
                        let bit = rng.random_range(0..byte_size * 8);
                        if let Some(byte) = hash.get_mut(bit / 8) {
                            *byte ^= 1 << (bit % 8);
                        }
                    }
                    let entry = create_random_file_entry(hash, &format!("file_{file_number:05}.txt"));
                    add_hashes(&mut similar_images.image_hashes, vec![entry]);
                    file_number += 1;
                }
            }
            similar_images.find_similar_hashes(&Arc::default(), None);
            let groups = similar_images.get_similar_images();
            let files_count: usize = groups.iter().map(Vec::len).sum();
            let difference_sum: u64 = groups.iter().flatten().map(|entry| u64::from(entry.difference)).sum();
            assert_eq!(
                (groups.len(), files_count, difference_sum),
                expected,
                "byte_size={byte_size} tolerance={tolerance}"
            );
        }
    }

    fn add_hashes(hashmap: &mut IndexMap<ImHash, Vec<ImagesEntry>>, file_entries: Vec<ImagesEntry>) {
        for fe in file_entries {
            for hash in &fe.hashes {
                hashmap.entry(hash.clone()).or_default().push(fe.clone());
            }
        }
    }

    fn create_random_file_entry(hash: Vec<u8>, name: &str) -> ImagesEntry {
        ImagesEntry {
            path: PathBuf::from(name.to_string()),
            size: 0,
            width: 100,
            height: 100,
            modified_date: 0,
            hashes: vec![hash],
            difference: 0,
        }
    }
}

#[cfg(test)]
mod connect_results_tests {
    use image_hasher::{FilterType, HashAlg};
    use indexmap::{IndexMap, IndexSet};

    use super::*;

    #[test]
    fn test_connect_results_real_case() {
        let params = SimilarImagesParameters::new(
            10,
            8,
            HashAlg::Gradient,
            FilterType::Lanczos3,
            false,
            false,
            GeometricInvariance::Off,
        );
        let _finder = SimilarImages::new(params);

        let hash1: ImHash = vec![59, 41, 53, 27, 19, 143, 228, 228];
        let hash2: ImHash = vec![57, 41, 60, 155, 51, 173, 204, 228];
        let hash3: ImHash = vec![28, 222, 206, 192, 203, 157, 25, 24];

        let partial_results = vec![
            (&hash1, vec![(9, &hash2), (43, &hash3)]),
            (&hash2, vec![(9, &hash1), (38, &hash3)]),
            (&hash3, vec![(38, &hash2), (43, &hash1)]),
        ];

        let mut hashes_parents: IndexMap<ImHash, u32> = IndexMap::new();
        let mut hashes_similarity: IndexMap<ImHash, (ImHash, u32)> = IndexMap::new();
        let hashes_with_multiple_images: IndexSet<ImHash> = IndexSet::new();

        assert_eq!(hashes_parents.len(), 0);
        assert_eq!(hashes_similarity.len(), 0);

        SimilarImages::connect_results_simplified(
            partial_results,
            &mut hashes_parents,
            &mut hashes_similarity,
            &hashes_with_multiple_images,
        );

        assert_eq!(hashes_parents.len(), 1);
        assert_eq!(hashes_similarity.len(), 2);
    }
}

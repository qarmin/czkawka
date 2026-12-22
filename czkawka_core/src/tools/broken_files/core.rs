use std::{
    collections::BTreeMap,
    fs::File,
    mem, panic,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use crossbeam_channel::Sender;
use log::{debug, error};
use lopdf::Document;
use rayon::prelude::*;
use vidia::check::{CheckOptions, Depth, Verdict, check as vidia_check};

use crate::{
    common::{
        cache::{
            CACHE_BROKEN_FILES_VERSION, load_and_split_cache_generalized_by_path,
            save_and_connect_cache_generalized_by_path,
        },
        consts::{
            AUDIO_FILES_EXTENSIONS, BZ2_FILES_EXTENSIONS, FONT_FILES_EXTENSIONS, GZ_FILES_EXTENSIONS,
            JSON_FILES_EXTENSIONS, PDF_FILES_EXTENSIONS, SEVENZ_FILES_EXTENSIONS, SVG_FILES_EXTENSIONS,
            TAR_FILES_EXTENSIONS, TOML_FILES_EXTENSIONS, VIDEO_FILES_EXTENSIONS, XML_FILES_EXTENSIONS,
            XZ_FILES_EXTENSIONS, YAML_FILES_EXTENSIONS, ZIP_FILES_EXTENSIONS, ZST_FILES_EXTENSIONS,
        },
        create_crash_message_generic,
        dir_traversal::{DirTraversalBuilder, DirTraversalResult},
        image::check_image_decodes_strictly,
        image_extensions::BROKEN_IMAGE_FILES_EXTENSIONS,
        model::{ToolType, WorkContinueStatus},
        normalize_error_string,
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::{check_if_stop_received, prepare_thread_handler_common},
        scope_timer::ScopeTimer,
        tool_data::CommonToolData,
    },
    helpers::audio_checker,
    tools::{
        broken_files::{
            BrokenEntry, BrokenFiles, BrokenFilesParameters, CheckedTypes, CheckedTypesSingle, Info, TypeOfFile,
            repair::assess_broken_entries, xml_encoding::xml_bytes_as_utf8,
        },
        file_repair::Repairability,
    },
};

/// These formats are parsed whole in memory, so a bigger file is left unchecked instead of exhausting the RAM.
const MAX_MARKUP_BYTES: u64 = 128 * 1024 * 1024;

fn check_markup_size(path: &Path) -> std::io::Result<()> {
    if std::fs::metadata(path)?.len() > MAX_MARKUP_BYTES {
        return Err(std::io::Error::other("file too big to check"));
    }
    Ok(())
}

fn read_markup(path: &Path) -> std::io::Result<Vec<u8>> {
    check_markup_size(path)?;
    std::fs::read(path)
}

fn read_markup_text(path: &Path) -> std::io::Result<String> {
    check_markup_size(path)?;
    std::fs::read_to_string(path)
}

impl BrokenFiles {
    pub fn new(params: BrokenFilesParameters) -> Self {
        Self {
            common_data: CommonToolData::new(ToolType::BrokenFiles),
            information: Info::default(),
            files_to_check: Default::default(),
            broken_files: Default::default(),
            params,
        }
    }

    pub(crate) fn check_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("check_files");
        let result = DirTraversalBuilder::new()
            .group_by(|_fe| ())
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
                self.files_to_check = grouped_file_entries
                    .into_values()
                    .flatten()
                    .map(|fe| {
                        let broken_entry = fe.into_broken_entry();
                        (broken_entry.path.to_string_lossy().to_string(), broken_entry)
                    })
                    .collect();
                self.common_data.text_messages.warnings.extend(warnings);
                debug!("check_files - Found {} files to check.", self.files_to_check.len());
                WorkContinueStatus::Continue
            }

            DirTraversalResult::Stopped => WorkContinueStatus::Stop,
        }
    }

    fn check_broken_image(mut file_entry: BrokenEntry) -> BrokenEntry {
        let error = check_image_decodes_strictly(&file_entry.path.to_string_lossy())
            .err()
            .map(|e| normalize_error_string(&e));
        file_entry.errors.insert(CheckedTypesSingle::Image, error);
        file_entry
    }

    fn check_broken_zip(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let error = match zip::ZipArchive::new(file) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_7z(mut file_entry: BrokenEntry) -> BrokenEntry {
        let error = match sevenz_rust2::Archive::open(&file_entry.path) {
            Err(sevenz_rust2::Error::PasswordRequired) | Ok(_) => None,
            Err(e) => Some(normalize_error_string(&e.to_string())),
        };
        file_entry.errors.insert(CheckedTypesSingle::Archive, error);
        file_entry
    }

    fn check_broken_gz(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let mut decoder = flate2::read::GzDecoder::new(file);
                let error = match std::io::copy(&mut decoder, &mut std::io::sink()) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_zst(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let error = match ruzstd::decoding::StreamingDecoder::new(file) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(mut decoder) => match std::io::copy(&mut decoder, &mut std::io::sink()) {
                        Err(e) => Some(normalize_error_string(&e.to_string())),
                        Ok(_) => None,
                    },
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_tar(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let mut archive = tar::Archive::new(file);
                let error = match archive.entries() {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(entries) => {
                        let mut err: Option<String> = None;
                        for entry in entries {
                            if let Err(e) = entry {
                                err = Some(normalize_error_string(&e.to_string()));
                                break;
                            }
                        }
                        err
                    }
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }
    fn check_broken_json(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        let file = File::open(&file_entry.path).ok()?;
        let error = match serde_json::from_reader::<_, serde::de::IgnoredAny>(std::io::BufReader::new(file)) {
            Err(e) if e.is_io() => return None,
            Err(e) => Some(normalize_error_string(&e.to_string())),
            Ok(_) => None,
        };
        file_entry.errors.insert(CheckedTypesSingle::Markup, error);
        Some(file_entry)
    }

    fn check_broken_xml(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match read_markup(&file_entry.path) {
            Ok(data) => {
                let error = match xml_bytes_as_utf8(&data) {
                    Err(e) => Some(normalize_error_string(&e)),
                    Ok(utf8) => {
                        let mut reader = quick_xml::Reader::from_reader(utf8.as_ref());
                        reader.config_mut().check_end_names = true;
                        loop {
                            match reader.read_event() {
                                Err(e) => break Some(normalize_error_string(&e.to_string())),
                                Ok(quick_xml::events::Event::Eof) => break None,
                                Ok(_) => {}
                            }
                        }
                    }
                };
                file_entry.errors.insert(CheckedTypesSingle::Markup, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_toml(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match read_markup_text(&file_entry.path) {
            Ok(text) => {
                let error = match toml::from_str::<toml::Table>(&text) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Markup, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_yaml(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match read_markup_text(&file_entry.path) {
            Ok(text) => {
                let error = match yaml_rust2::YamlLoader::load_from_str(&text) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Markup, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_svg(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match read_markup(&file_entry.path) {
            Ok(data) => {
                let error = match imagia::Decode::new(&data).svg_tree() {
                    Err(e) => Some(normalize_error_string(&format!("{e:?}"))),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Markup, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_bz2(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let mut decoder = bzip2_rs::DecoderReader::new(file);
                let error = match std::io::copy(&mut decoder, &mut std::io::sink()) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_xz(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match File::open(&file_entry.path) {
            Ok(file) => {
                let mut reader = std::io::BufReader::new(file);
                let error = match lzma_rs::xz_decompress(&mut reader, &mut std::io::sink()) {
                    Err(e) => Some(normalize_error_string(&e.to_string())),
                    Ok(()) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Archive, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_font(mut file_entry: BrokenEntry) -> Option<BrokenEntry> {
        match std::fs::read(&file_entry.path) {
            Ok(data) => {
                let error = match ttf_parser::Face::parse(&data, 0) {
                    Err(e) => Some(normalize_error_string(&format!("{e:?}"))),
                    Ok(_) => None,
                };
                file_entry.errors.insert(CheckedTypesSingle::Font, error);
                Some(file_entry)
            }
            Err(_inspected) => None,
        }
    }

    fn check_broken_audio(mut file_entry: BrokenEntry, stop_flag: &Arc<AtomicBool>) -> Option<BrokenEntry> {
        let error = match audio_checker::parse_audio_file(&file_entry.path, stop_flag) {
            Err(audio_checker::AudioCheckError::Other(err_str)) => Some(normalize_error_string(&err_str)),
            Ok(None) => return None, // stop flag was set
            Err(audio_checker::AudioCheckError::UnsupportedCodec) | Ok(Some(())) => None,
        };
        file_entry.errors.insert(CheckedTypesSingle::Audio, error);
        Some(file_entry)
    }
    fn check_broken_pdf(mut file_entry: BrokenEntry) -> BrokenEntry {
        let error = match File::open(&file_entry.path) {
            Ok(file) => match Document::load_from(file) {
                Err(e) => Some(normalize_error_string(&e.to_string())),
                Ok(_) => None,
            },
            Err(e) => Some(normalize_error_string(&e.to_string())),
        };
        file_entry.errors.insert(CheckedTypesSingle::Pdf, error);
        file_entry
    }

    fn check_broken_video_with_vidia(
        mut file_entry: BrokenEntry,
        stop_flag: &Arc<AtomicBool>,
        depth: Depth,
        checked_type: CheckedTypesSingle,
    ) -> Option<BrokenEntry> {
        let options = CheckOptions {
            control: vidia::Control::from(vidia::Cancel::from_flag(Arc::clone(stop_flag))),
            depth,
            stop_early: true,
            ..CheckOptions::default()
        };
        let result = vidia::MappedFile::open(&file_entry.path).and_then(|file| vidia_check(&file, &options));
        let error = match result {
            Err(vidia::Error::Cancelled) => return None,
            Err(e) => {
                debug!("Failed to check {:?}: {e}", file_entry.path);
                None
            }
            Ok(report) => match report.verdict {
                Verdict::Damaged => {
                    Some(normalize_error_string(&report.problems.first().map_or_else(
                        || "damaged video".to_string(),
                        |problem| problem.message.clone(),
                    )))
                }
                Verdict::Unsupported if report.is_unrecognized() => Some("file not recognized".to_string()),
                Verdict::Intact | Verdict::Unsupported => None,
            },
        };
        file_entry.errors.insert(checked_type, error);
        Some(file_entry)
    }

    fn check_broken_video(
        mut file_entry: BrokenEntry,
        stop_flag: &Arc<AtomicBool>,
        checked_types: CheckedTypes,
    ) -> Option<BrokenEntry> {
        if checked_types.contains(CheckedTypes::VIDEO_STRUCTURE)
            && !file_entry.errors.contains_key(&CheckedTypesSingle::VideoStructure)
        {
            file_entry = Self::check_broken_video_with_vidia(
                file_entry,
                stop_flag,
                Depth::Structure,
                CheckedTypesSingle::VideoStructure,
            )?;
        }
        if checked_types.contains(CheckedTypes::VIDEO_FULL)
            && !file_entry.errors.contains_key(&CheckedTypesSingle::VideoFull)
        {
            file_entry =
                Self::check_broken_video_with_vidia(file_entry, stop_flag, Depth::Full, CheckedTypesSingle::VideoFull)?;
        }
        Some(file_entry)
    }

    pub(crate) fn video_entry_missing_required_checks(file_entry: &BrokenEntry, checked_types: CheckedTypes) -> bool {
        if check_extension_availability(&file_entry.path) != Some(TypeOfFile::Video) {
            return false;
        }
        (checked_types.contains(CheckedTypes::VIDEO_STRUCTURE)
            && !file_entry.errors.contains_key(&CheckedTypesSingle::VideoStructure))
            || (checked_types.contains(CheckedTypes::VIDEO_FULL)
                && !file_entry.errors.contains_key(&CheckedTypesSingle::VideoFull))
    }

    pub(crate) fn move_cached_entries_missing_required_checks(
        records_already_cached: &mut BTreeMap<String, BrokenEntry>,
        non_cached_files_to_check: &mut BTreeMap<String, BrokenEntry>,
        checked_types: CheckedTypes,
    ) {
        let keys_to_recheck: Vec<String> = records_already_cached
            .iter()
            .filter(|(_, file_entry)| Self::video_entry_missing_required_checks(file_entry, checked_types))
            .map(|(path, _)| path.clone())
            .collect();

        for path in keys_to_recheck {
            if let Some(file_entry) = records_already_cached.remove(&path) {
                non_cached_files_to_check.insert(path, file_entry);
            }
        }
    }

    fn load_cache(
        &mut self,
    ) -> (
        BTreeMap<String, BrokenEntry>,
        BTreeMap<String, BrokenEntry>,
        BTreeMap<String, BrokenEntry>,
    ) {
        let _timer = ScopeTimer::debug("load_cache");
        load_and_split_cache_generalized_by_path(
            &get_broken_files_cache_file(),
            mem::take(&mut self.files_to_check),
            self,
        )
    }

    fn save_to_cache(&mut self, vec_file_entry: &[BrokenEntry], loaded_hash_map: BTreeMap<String, BrokenEntry>) {
        let _timer = ScopeTimer::debug("save_to_cache");
        save_and_connect_cache_generalized_by_path(
            &get_broken_files_cache_file(),
            vec_file_entry,
            loaded_hash_map,
            self,
        );
    }

    fn file_type_to_checked_type_single(file_type: TypeOfFile) -> CheckedTypesSingle {
        match file_type {
            TypeOfFile::Image => CheckedTypesSingle::Image,
            TypeOfFile::ArchiveZip
            | TypeOfFile::Archive7z
            | TypeOfFile::ArchiveGz
            | TypeOfFile::ArchiveTar
            | TypeOfFile::ArchiveZst
            | TypeOfFile::ArchiveBz2
            | TypeOfFile::ArchiveXz => CheckedTypesSingle::Archive,
            TypeOfFile::Audio => CheckedTypesSingle::Audio,
            TypeOfFile::Pdf => CheckedTypesSingle::Pdf,
            TypeOfFile::Video => CheckedTypesSingle::VideoStructure,
            TypeOfFile::Font => CheckedTypesSingle::Font,
            TypeOfFile::Json | TypeOfFile::Xml | TypeOfFile::Toml | TypeOfFile::Yaml | TypeOfFile::Svg => {
                CheckedTypesSingle::Markup
            }
        }
    }

    fn check_file(
        file_entry: BrokenEntry,
        stop_flag: &Arc<AtomicBool>,
        checked_types: CheckedTypes,
    ) -> Option<Option<BrokenEntry>> {
        let Some(file_type) = check_extension_availability(&file_entry.path) else {
            error!("Unknown file type of: {file_entry:?}");
            debug_assert!(false, "Unknown file type: {:?}", file_entry.path);
            return Some(None);
        };

        let mut file_entry_fallback = file_entry.clone();

        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| match file_type {
            TypeOfFile::Image => Some(Some(Self::check_broken_image(file_entry))),
            TypeOfFile::ArchiveZip => Some(Self::check_broken_zip(file_entry)),
            TypeOfFile::Archive7z => Some(Some(Self::check_broken_7z(file_entry))),
            TypeOfFile::ArchiveGz => Some(Self::check_broken_gz(file_entry)),
            TypeOfFile::ArchiveTar => Some(Self::check_broken_tar(file_entry)),
            TypeOfFile::ArchiveZst => Some(Self::check_broken_zst(file_entry)),
            TypeOfFile::Font => Some(Self::check_broken_font(file_entry)),
            TypeOfFile::Json => Some(Self::check_broken_json(file_entry)),
            TypeOfFile::Xml => Some(Self::check_broken_xml(file_entry)),
            TypeOfFile::Toml => Some(Self::check_broken_toml(file_entry)),
            TypeOfFile::Yaml => Some(Self::check_broken_yaml(file_entry)),
            TypeOfFile::Svg => Some(Self::check_broken_svg(file_entry)),
            TypeOfFile::ArchiveBz2 => Some(Self::check_broken_bz2(file_entry)),
            TypeOfFile::ArchiveXz => Some(Self::check_broken_xz(file_entry)),
            TypeOfFile::Audio => Self::check_broken_audio(file_entry, stop_flag).map(Some),
            TypeOfFile::Pdf => Some(Some(Self::check_broken_pdf(file_entry))),
            TypeOfFile::Video => Self::check_broken_video(file_entry, stop_flag, checked_types).map(Some),
        }));

        if let Ok(v) = result {
            v
        } else {
            let checked_type_single = Self::file_type_to_checked_type_single(file_type);
            let message = create_crash_message_generic(&file_entry_fallback.path.to_string_lossy());
            error!("{message}");
            file_entry_fallback.errors.insert(checked_type_single, Some(message));
            Some(Some(file_entry_fallback))
        }
    }

    pub(crate) fn look_for_broken_files(
        &mut self,
        stop_flag: &Arc<AtomicBool>,
        progress_sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let _timer = ScopeTimer::debug("look_for_broken_files");
        if self.files_to_check.is_empty() {
            return WorkContinueStatus::Continue;
        }

        let (loaded_hash_map, mut records_already_cached, mut non_cached_files_to_check) = self.load_cache();

        let checked_types = self.params.checked_types;
        Self::move_cached_entries_missing_required_checks(
            &mut records_already_cached,
            &mut non_cached_files_to_check,
            checked_types,
        );

        let progress_handler = prepare_thread_handler_common(
            progress_sender,
            ToolStage::BrokenFilesChecking {
                with_assessment: self.params.repair_assessment.is_some(),
            },
            non_cached_files_to_check.len(),
            non_cached_files_to_check.values().map(|item| item.size).sum::<u64>(),
        );

        let non_cached_files_to_check = non_cached_files_to_check.into_iter().collect::<Vec<_>>();

        debug!("look_for_broken_files - started finding for broken files");
        let mut vec_file_entry: Vec<BrokenEntry> = non_cached_files_to_check
            .into_par_iter()
            .with_max_len(3)
            .map(|(_, file_entry)| {
                if check_if_stop_received(stop_flag) {
                    return None;
                }

                let size = file_entry.size;
                let res = Self::check_file(file_entry, stop_flag, checked_types);

                progress_handler.increase_items(1);
                progress_handler.increase_size(size);

                res
            })
            .while_some()
            .flatten()
            .collect::<Vec<BrokenEntry>>();
        debug!("look_for_broken_files - ended finding for broken files");

        progress_handler.join_thread();

        // Just connect loaded results with already calculated
        vec_file_entry.extend(records_already_cached.into_values());

        let assessment_finished = self
            .params
            .repair_assessment
            .is_none_or(|params| assess_broken_entries(&mut vec_file_entry, &params, stop_flag, progress_sender));

        self.save_to_cache(&vec_file_entry, loaded_hash_map);
        if !assessment_finished {
            return WorkContinueStatus::Stop;
        }

        let only_repairable = self.params.only_repairable && self.params.repair_assessment.is_some();
        self.broken_files = vec_file_entry
            .into_iter()
            .filter(|f| {
                f.has_errors() && (!only_repairable || matches!(f.repairability, Some(Repairability::Repairable(..))))
            })
            .collect();

        self.information.number_of_broken_files = self.broken_files.len();
        debug!("Found {} broken files.", self.information.number_of_broken_files);
        // Clean unused data
        self.files_to_check = Default::default();

        if check_if_stop_received(stop_flag) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        }
    }
}

#[expect(clippy::string_slice)] // Valid, because we address up to the dot, which is known ascii character
fn check_extension_availability(full_name: &Path) -> Option<TypeOfFile> {
    let Some(file_name) = full_name.file_name() else {
        error!("Missing file name in file - \"{}\"", full_name.to_string_lossy());
        debug_assert!(false, "Missing file name in file - \"{}\"", full_name.to_string_lossy());
        return None;
    };

    // Faster manual conversion than using Path::extension()
    let file_name_str = file_name.to_str()?;
    let extension_idx = file_name_str.rfind('.')?;
    let extension_str = &file_name_str[extension_idx + 1..];

    let extension_lowercase = extension_str.to_ascii_lowercase();

    if BROKEN_IMAGE_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Image)
    } else if ZIP_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveZip)
    } else if SEVENZ_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Archive7z)
    } else if GZ_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveGz)
    } else if TAR_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveTar)
    } else if ZST_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveZst)
    } else if FONT_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Font)
    } else if JSON_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Json)
    } else if SVG_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Svg)
    } else if XML_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Xml)
    } else if TOML_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Toml)
    } else if YAML_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Yaml)
    } else if BZ2_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveBz2)
    } else if XZ_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::ArchiveXz)
    } else if PDF_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Pdf)
    } else if AUDIO_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Audio)
    } else if VIDEO_FILES_EXTENSIONS.contains(&extension_lowercase.as_str()) {
        Some(TypeOfFile::Video)
    } else {
        error!(
            "File with unknown extension: \"{}\" - {extension_lowercase}",
            full_name.to_string_lossy()
        );
        debug_assert!(
            false,
            "File with unknown extension - \"{}\" - {extension_lowercase}",
            full_name.to_string_lossy()
        );
        None
    }
}

pub fn get_broken_files_cache_file() -> String {
    format!("cache_broken_files_{CACHE_BROKEN_FILES_VERSION}.bin")
}

//! Krokiet's command line (`czkawka_core::common::basic_gui_cli`): folders to include, exclude or reference, the tool,
//! the preset and the automatic scan.

use czkawka_core::common::{basic_gui_cli::CliResult, model::ToolType};
use zelazo::app::{App, Task};

use crate::{
    DataSource, Krokiet, Msg, PathEntry, Screen,
    data::Tool,
    options::Combo,
    presets::{self, PresetAction},
};

/// The tools the command line can name; Disk Usage and File Search have no name there.
fn tool_of(tool: ToolType) -> Option<Tool> {
    Some(match tool {
        ToolType::Duplicate => Tool::DuplicateFiles,
        ToolType::EmptyFolders => Tool::EmptyFolders,
        ToolType::EmptyFiles => Tool::EmptyFiles,
        ToolType::InvalidSymlinks => Tool::InvalidSymlinks,
        ToolType::BrokenFiles => Tool::BrokenFiles,
        ToolType::BadExtensions => Tool::BadExtensions,
        ToolType::BadNames => Tool::BadNames,
        ToolType::BigFile => Tool::BigFiles,
        ToolType::SameMusic => Tool::MusicDuplicates,
        ToolType::SimilarImages => Tool::SimilarImages,
        ToolType::SimilarVideos => Tool::SimilarVideos,
        ToolType::TemporaryFiles => Tool::TemporaryFiles,
        ToolType::ExifRemover => Tool::ExifRemover,
        ToolType::VideoOptimizer => Tool::VideoOptimizer,
        ToolType::DiskUsage | ToolType::FileSearch | ToolType::None => return None,
    })
}

/// The last of the presets: the one a start from the command line uses.
const RESERVED_PRESET: usize = 10;

fn entries(paths: &[String], referenced: &[String]) -> Vec<PathEntry> {
    paths
        .iter()
        .map(|path| PathEntry {
            reference: referenced.contains(path),
            ..PathEntry::new(path)
        })
        .collect()
}

impl Krokiet {
    /// Applies what the command line asked for to the freshly started application.
    pub fn apply_cli(&mut self, cli: &CliResult) {
        self.kept_default_preset = Some(self.settings.chosen_index(Combo::Preset));
        if let Some(number) = cli.preset {
            let index = number.saturating_sub(1).unsigned_abs() as usize;
            self.settings.choices.insert(Combo::Preset, index);
            let report = presets::act(&mut self.settings, PresetAction::Load, true);
            self.messages.push(report);
            crate::base_config::load(&mut self.settings);
            self.load_paths(index);
        } else if self.source == DataSource::Real {
            self.use_reserved_preset();
        }
        if !cli.included_items.is_empty() || !cli.excluded_items.is_empty() {
            self.included = entries(&cli.included_items, &cli.referenced_items);
            self.excluded = entries(&cli.excluded_items, &[]);
        }
        if let Some(tool) = cli.tool.and_then(tool_of) {
            drop(self.update(Msg::Show(Screen::Tool(tool))));
        }
        self.start_scan = cli.start_scan;
        self.exit_after_scan = cli.exit_after_scan;
    }

    /// Without `-p` the command line starts with the reserved preset (Krokiet's "CLI Folders"): its own saved settings
    /// or the defaults, so that what the run changes does not overwrite the preset the user works with.
    fn use_reserved_preset(&mut self) {
        self.settings.choices.insert(Combo::Preset, RESERVED_PRESET);
        drop(presets::act(&mut self.settings, PresetAction::Reset, true));
        match crate::persist::load(&mut self.settings, RESERVED_PRESET) {
            Ok(_) => self.load_paths(RESERVED_PRESET),
            Err(error) => self.messages.push(error),
        }
        crate::base_config::load(&mut self.settings);
    }

    /// The scan the command line asked for, started at the first size message (zelazo has no start hook in the pinned
    /// version).
    pub(crate) fn startup_task(&mut self) -> Task<Msg> {
        if std::mem::take(&mut self.start_scan) {
            return self.update(Msg::Scan);
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_sets_folders_tool_and_scan() {
        let mut app = Krokiet::mock();
        app.apply_cli(&CliResult {
            included_items: vec!["/a".to_owned(), "/b".to_owned()],
            excluded_items: vec!["/c".to_owned()],
            referenced_items: vec!["/b".to_owned()],
            tool: Some(ToolType::SimilarImages),
            preset: None,
            start_scan: true,
            exit_after_scan: false,
        });
        assert_eq!(app.tool, Tool::SimilarImages);
        assert_eq!(
            app.included.iter().map(|entry| entry.reference).collect::<Vec<_>>(),
            [false, true]
        );
        assert_eq!(app.excluded.len(), 1);
        assert!(app.start_scan);
    }
}

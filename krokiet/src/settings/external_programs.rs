use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{
    ExternalProgram, ExternalProgramFiles, MainWindow, Settings,
    connect_external_programs::{is_configured, update_configured_state},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExternalProgramFilesSettings {
    #[default]
    Any,
    Images,
    Videos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalProgramSettings {
    pub path: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub files: ExternalProgramFilesSettings,
}

impl From<&ExternalProgramSettings> for ExternalProgram {
    fn from(settings: &ExternalProgramSettings) -> Self {
        Self {
            path: settings.path.as_str().into(),
            arguments: settings.arguments.as_str().into(),
            files: match settings.files {
                ExternalProgramFilesSettings::Any => ExternalProgramFiles::Any,
                ExternalProgramFilesSettings::Images => ExternalProgramFiles::Images,
                ExternalProgramFilesSettings::Videos => ExternalProgramFiles::Videos,
            },
        }
    }
}

impl From<&ExternalProgram> for ExternalProgramSettings {
    fn from(program: &ExternalProgram) -> Self {
        Self {
            path: program.path.to_string(),
            arguments: program.arguments.to_string(),
            files: match program.files {
                ExternalProgramFiles::Any => ExternalProgramFilesSettings::Any,
                ExternalProgramFiles::Images => ExternalProgramFilesSettings::Images,
                ExternalProgramFiles::Videos => ExternalProgramFilesSettings::Videos,
            },
        }
    }
}

pub(crate) fn set_external_programs_to_gui(app: &MainWindow, programs: &[ExternalProgramSettings]) {
    set_external_programs_model(app, programs.iter().map(ExternalProgram::from).collect());
}

// An empty row is always left, so the first program can be typed in without adding a row
pub(crate) fn set_external_programs_model(app: &MainWindow, mut programs: Vec<ExternalProgram>) {
    if programs.is_empty() {
        programs.push(ExternalProgram::default());
    }
    app.global::<Settings>()
        .set_external_programs(ModelRc::new(VecModel::from(programs)));
    update_configured_state(app);
}

pub(crate) fn collect_external_programs(app: &MainWindow) -> Vec<ExternalProgramSettings> {
    app.global::<Settings>()
        .get_external_programs()
        .iter()
        .filter(is_configured)
        .map(|program| ExternalProgramSettings::from(&program))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_survive_json_and_gui_round_trip() {
        let programs = [
            ExternalProgramFilesSettings::Any,
            ExternalProgramFilesSettings::Images,
            ExternalProgramFilesSettings::Videos,
        ]
        .map(|files| ExternalProgramSettings {
            path: "/usr/bin/video-compare".to_string(),
            arguments: "-m hstack %1 %2".to_string(),
            files,
        });

        let json = serde_json::to_string(&programs).unwrap();
        let loaded = serde_json::from_str::<Vec<ExternalProgramSettings>>(&json).unwrap();
        assert_eq!(loaded, programs);

        let from_gui = loaded
            .iter()
            .map(|settings| ExternalProgramSettings::from(&ExternalProgram::from(settings)))
            .collect::<Vec<_>>();
        assert_eq!(from_gui, programs);
    }

    #[test]
    fn only_path_is_required_in_config() {
        let program = serde_json::from_str::<ExternalProgramSettings>(r#"{"path": "meld"}"#).unwrap();
        assert_eq!(program.arguments, "");
        assert_eq!(program.files, ExternalProgramFilesSettings::Any);
    }
}

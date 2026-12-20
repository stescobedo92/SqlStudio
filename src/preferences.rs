use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Es,
}

pub type Translate = fn(&'static str, &'static str) -> &'static str;

impl Language {
    pub fn translator(self) -> Translate {
        match self {
            Self::En => |en, _| en,
            Self::Es => |_, es| es,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub theme: Theme,
    pub preview_rows: usize,
    pub limit_simple: bool,
    /// Record editor runs in the encrypted query history.
    pub save_history: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: Theme::Light,
            preview_rows: 100,
            limit_simple: true,
            save_history: true,
        }
    }
}

impl Preferences {
    pub(crate) fn directories() -> Option<ProjectDirs> {
        ProjectDirs::from("com", "stescobedo92", "SqlStudio")
    }

    pub fn load() -> Self {
        Self::directories()
            .map(|d| Self::read(d.config_dir()))
            .unwrap_or_default()
    }

    fn read(dir: &Path) -> Self {
        Self::read_saved(dir).unwrap_or_default()
    }

    /// The saved settings, or none before the first save or when the file
    /// cannot be read.
    pub fn saved() -> Option<Self> {
        Self::directories().and_then(|d| Self::read_saved(d.config_dir()))
    }

    fn read_saved(dir: &Path) -> Option<Self> {
        fs::read(dir.join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    }

    pub fn save(self) -> Result<()> {
        let dirs = Self::directories().context("Missing settings directory")?;
        self.write(dirs.config_dir())
    }

    fn write(self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, &self)?;
        file.persist(dir.join("settings.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_only_ui_settings_and_defaults_to_english() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert_eq!(Preferences::read(dir).language, Language::En);
        assert_eq!(Preferences::read_saved(dir), None, "nothing saved yet");
        let settings = Preferences {
            language: Language::Es,
            theme: Theme::Dark,
            preview_rows: 20,
            limit_simple: false,
            save_history: false,
        };
        settings.write(dir)?;
        assert_eq!(Preferences::read(dir), settings);
        assert_eq!(Preferences::read_saved(dir), Some(settings));
        let path = dir.join("settings.json");
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(
            json,
            serde_json::json!({"language":"es", "theme":"dark","preview_rows":20,"limit_simple":false,"save_history":false})
        );
        fs::write(&path, r#"{"language":"es","theme":"dark"}"#)?;
        assert_eq!(Preferences::read(dir).preview_rows, 100);
        // Settings from earlier versions keep recording query history.
        assert!(Preferences::read(dir).save_history);
        Preferences::default().write(dir)?;
        assert_eq!(Preferences::read(dir), Preferences::default());
        fs::write(path, "{")?;
        assert_eq!(Preferences::read(dir), Preferences::default());
        assert_eq!(Preferences::read_saved(dir), None);
        Ok(())
    }
}

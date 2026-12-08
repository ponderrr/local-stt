//! User settings, persisted as JSON under `~/.whispertype`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::models::Model;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` until the user picks a downloaded model.
    pub model: Option<Model>,
    /// Input device name. `None` is the system default.
    pub mic: Option<String>,
    /// Whisper language code. `None` lets Whisper detect it.
    pub language: Option<String>,
}

pub fn home() -> PathBuf {
    std::env::home_dir()
        .unwrap_or_default()
        .join(".whispertype")
}

fn path() -> PathBuf {
    home().join("settings.json")
}

impl Settings {
    /// Missing or unreadable settings fall back to defaults; there is nothing to migrate.
    pub fn load() -> Self {
        fs::read_to_string(path())
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        fs::create_dir_all(home()).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path(), json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use crate::models::Model;

    #[test]
    fn json_shape_matches_the_frontend() -> Result<(), serde_json::Error> {
        let s = Settings {
            model: Some(Model::LargeV3Turbo),
            mic: None,
            language: Some("en".into()),
        };
        assert_eq!(
            serde_json::to_string(&s)?,
            r#"{"model":"large-v3-turbo","mic":null,"language":"en"}"#
        );
        Ok(())
    }

    #[test]
    fn unknown_or_missing_fields_fall_back_to_defaults() -> Result<(), serde_json::Error> {
        let old = r#"{"version":1,"default_model":"distil-large-v3","language":"auto"}"#;
        let s: Settings = serde_json::from_str(old)?;
        assert_eq!(
            s,
            Settings {
                language: Some("auto".into()),
                ..Settings::default()
            }
        );
        Ok(())
    }
}

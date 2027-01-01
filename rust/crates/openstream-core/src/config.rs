//! Application settings and platform-provided directories.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppPaths {
    pub data: PathBuf,
    pub cache: PathBuf,
    pub downloads: PathBuf,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    #[default]
    Brand,
    Lime,
    Sky,
    Orange,
    Violet,
    Pink,
    Red,
    Teal,
    Gold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schema_version: u32,
    pub theme: ThemeMode,
    pub accent: Accent,
    pub search_limit: usize,
    pub extensions: BTreeMap<String, BTreeMap<String, Value>>,
    pub extension_states: BTreeMap<String, ExtensionState>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: 1,
            theme: ThemeMode::Dark,
            accent: Accent::Brand,
            search_limit: 100,
            extensions: BTreeMap::new(),
            extension_states: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionState {
    pub enabled: bool,
    pub selected: bool,
}

impl Default for ExtensionState {
    fn default() -> Self {
        Self {
            enabled: true,
            selected: true,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("unsupported config version {0}")]
    Version(u32),
    #[error("search limit must be positive")]
    Limit,
    #[error("could not read or write settings: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid settings JSON: {0}")]
    Json(#[from] serde_json::Error),
}

impl Config {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.schema_version != 1 {
            return Err(ConfigError::Version(self.schema_version));
        }
        if self.search_limit == 0 {
            return Err(ConfigError::Limit);
        }
        Ok(())
    }

    pub fn load(path: &std::path::Path) -> Result<Self, ConfigError> {
        match std::fs::read(path) {
            Ok(bytes) => {
                let config: Self = serde_json::from_slice(&bytes)?;
                config.validate()?;
                Ok(config)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), ConfigError> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_validation() {
        let mut config: Config = serde_json::from_str("{}").expect("defaults");
        assert_eq!(config.theme, ThemeMode::Dark);
        assert!(config.validate().is_ok());
        config.search_limit = 0;
        assert!(matches!(config.validate(), Err(ConfigError::Limit)));
        config.search_limit = 1;
        config.schema_version = 2;
        assert!(matches!(config.validate(), Err(ConfigError::Version(2))));
    }

    #[test]
    fn json_round_trip() {
        let config = Config {
            theme: ThemeMode::System,
            ..Config::default()
        };
        let json = serde_json::to_string(&config).expect("encode");
        assert_eq!(
            serde_json::from_str::<Config>(&json).expect("decode"),
            config
        );
    }
}

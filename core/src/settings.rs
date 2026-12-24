//! Configurações que permanecem entre sessões.

use std::{fs, path::Path};

use serde::{Deserialize, Serialize};

use crate::{Error, profile};

const FILE: &str = "settings.json";

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub profile: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            profile: profile::default().id.into(),
        }
    }
}

impl Settings {
    /// Um arquivo ausente ou ilegível vale como as configurações padrão.
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join(FILE))
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<(), Error> {
        fs::create_dir_all(dir).map_err(Error::write)?;
        let data = serde_json::to_vec_pretty(self).map_err(Error::write)?;
        let partial = dir.join(format!("{FILE}.tmp"));
        fs::write(&partial, data)
            .and_then(|()| fs::rename(&partial, dir.join(FILE)))
            .map_err(Error::write)
    }
}

//! As escolhas do usuário que valem entre uma sessão e outra.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{DoublePages, Error, Format, ReadingDirection, adjust::Adjustments};

const FILE: &str = "configuracoes.json";

/// Campos que faltarem no arquivo ficam com o padrão, para que uma versão nova
/// do app leia as configurações da anterior.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format: Format,
    /// Pasta de destino escolhida; `None` é a pasta padrão.
    pub destination: Option<PathBuf>,
    /// Identificador do Perfil. Vazio ou desconhecido vale como o padrão.
    pub profile: String,
    pub reading_direction: ReadingDirection,
    pub double_pages: DoublePages,
    pub adjustments: Adjustments,
}

/// Um arquivo ausente ou ilegível não impede o uso: valem os padrões.
pub fn load(dir: &Path) -> Settings {
    fs::read(dir.join(FILE))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

/// Grava como temporário e renomeia só no fim.
pub fn save(dir: &Path, settings: &Settings) -> Result<(), Error> {
    let data = serde_json::to_vec_pretty(settings).map_err(Error::write)?;
    fs::create_dir_all(dir).map_err(Error::write)?;
    let partial = dir.join(format!("{FILE}.tmp"));
    fs::write(&partial, data)
        .and_then(|()| fs::rename(&partial, dir.join(FILE)))
        .map_err(Error::write)
}

//! As escolhas do usuário que valem entre uma sessão e outra.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{DoublePages, Error, Format, ReadingDirection, adjust::Adjustments};

const FILE: &str = "configuracoes.json";

/// Campos que faltarem no arquivo ficam com o padrão, para que uma versão nova
/// do app leia as configurações da anterior. Os nomes são os que a tela lê; os
/// `alias` leem o arquivo gravado até a versão 0.1.0, com sublinhado.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub format: Format,
    /// Pasta de destino escolhida; `None` é a pasta padrão.
    pub destination: Option<PathBuf>,
    /// A pasta de adição automática do Calibre; sem ela, não há envio.
    pub calibre_folder: Option<PathBuf>,
    /// Identificador do Perfil. Vazio ou desconhecido vale como o padrão.
    pub profile: String,
    #[serde(alias = "reading_direction")]
    pub reading_direction: ReadingDirection,
    #[serde(alias = "double_pages")]
    pub double_pages: DoublePages,
    pub adjustments: Adjustments,
    /// Desliga a busca do autor na internet, que vem ligada.
    pub skip_author_search: bool,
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

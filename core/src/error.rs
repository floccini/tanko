use std::fmt;

use serde::Serialize;

/// Por que um Livro não foi gerado. Os textos para o usuário ficam nas cascas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Error {
    SourceNotFound,
    UnsupportedSource,
    UnreadableSource {
        detail: String,
    },
    PasswordProtected,
    NoImages,
    UnsupportedImage {
        name: String,
    },
    /// Imagens que não puderam ser lidas. O usuário pode converter sem elas.
    CorruptImages {
        names: Vec<String>,
    },
    /// Nenhuma imagem da Fonte pôde ser lida, então não há o que converter.
    NoReadableImages {
        names: Vec<String>,
    },
    Write {
        detail: String,
    },
    Converter {
        detail: String,
    },
}

impl Error {
    pub(crate) fn corrupt(name: &str) -> Self {
        Self::CorruptImages {
            names: vec![name.to_string()],
        }
    }

    pub(crate) fn write(error: impl fmt::Display) -> Self {
        Self::Write {
            detail: error.to_string(),
        }
    }

    pub(crate) fn unreadable(error: impl fmt::Display) -> Self {
        Self::UnreadableSource {
            detail: error.to_string(),
        }
    }
}

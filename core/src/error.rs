use std::fmt;

use serde::Serialize;

/// Por que um Livro não foi gerado. Os textos para o usuário ficam nas cascas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Error {
    SourceNotFound,
    UnsupportedSource,
    UnreadableSource { detail: String },
    PasswordProtected,
    NoImages,
    UnsupportedImage { name: String },
    CorruptImage { name: String },
    Write { detail: String },
    Converter { detail: String },
    UnknownProfile { name: String },
}

impl Error {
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

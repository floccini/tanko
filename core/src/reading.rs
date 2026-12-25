//! Como o Livro é lido: o Sentido e o tratamento das Páginas duplas.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadingDirection {
    /// Mangá.
    #[default]
    #[serde(rename = "rtl")]
    RightToLeft,
    /// HQ ocidental.
    #[serde(rename = "ltr")]
    LeftToRight,
}

impl ReadingDirection {
    /// A sigla usada dentro do Livro.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::RightToLeft => "rtl",
            Self::LeftToRight => "ltr",
        }
    }
}

/// O que fazer com uma imagem mais larga que alta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DoublePages {
    /// Uma Página para cada metade, na ordem do Sentido de leitura.
    #[default]
    Split,
    /// A imagem inteira, girada 90°.
    Rotate,
    /// As duas metades e, em seguida, a inteira girada.
    SplitAndRotate,
}

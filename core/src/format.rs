use serde::{Deserialize, Serialize};

/// Em que tipo de arquivo o Livro é gravado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// O Formato padrão. Provisório: o AZW3 puro pode aparecer sem Capa no Kindle, e isso só se
    /// confirma no aparelho (issue #3). Para trocar, mova o `#[default]`.
    #[default]
    Mobi,
    Azw3,
    Epub,
}

impl Format {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Mobi => "mobi",
            Self::Azw3 => "azw3",
            Self::Epub => "epub",
        }
    }
}

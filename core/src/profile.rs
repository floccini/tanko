//! Os Perfis. São dados: acrescentar um modelo é acrescentar uma linha em
//! [`PROFILES`].

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Profile {
    /// Identificador gravado nas configurações; não muda depois de publicado.
    pub id: &'static str,
    pub name: &'static str,
    /// Largura e altura em pixels. `None` no Perfil "Original".
    pub screen: Option<(u32, u32)>,
    pub color: bool,
    /// Se um Livro deste Perfil já foi conferido no aparelho.
    pub tested: bool,
}

const fn kindle(
    id: &'static str,
    name: &'static str,
    width: u32,
    height: u32,
    color: bool,
) -> Profile {
    Profile {
        id,
        name,
        screen: Some((width, height)),
        color,
        tested: false,
    }
}

/// O primeiro é o padrão. Resoluções do KCC (`image.py`), não da Amazon.
///
/// A do Paperwhite 2026 ainda precisa ser confirmada no aparelho (issue #3):
/// há uma análise que informa 1264×1680. Para corrigir, basta mudar a linha.
pub const PROFILES: &[Profile] = &[
    kindle(
        "paperwhite-2026",
        "Kindle Paperwhite (2026)",
        1272,
        1696,
        false,
    ),
    kindle(
        "paperwhite-2024",
        "Kindle Paperwhite (2024)",
        1272,
        1696,
        false,
    ),
    kindle(
        "paperwhite-2021",
        "Kindle Paperwhite (2021)",
        1236,
        1648,
        false,
    ),
    kindle(
        "paperwhite-2018",
        "Kindle Paperwhite (2018)",
        1072,
        1448,
        false,
    ),
    kindle("kindle", "Kindle básico (2024 e 2026)", 1072, 1448, false),
    kindle("colorsoft", "Kindle Colorsoft", 1272, 1696, true),
    kindle("scribe", "Kindle Scribe (2022 e 2024)", 1860, 2480, false),
    kindle("scribe-2025", "Kindle Scribe (2025)", 1986, 2648, false),
    kindle(
        "scribe-colorsoft",
        "Kindle Scribe Colorsoft",
        1986,
        2648,
        true,
    ),
    Profile {
        id: "original",
        name: "Original (não altera as imagens)",
        screen: None,
        color: true,
        // Não é um aparelho, então não há o que marcar como não testado.
        tested: true,
    },
];

pub fn default() -> &'static Profile {
    &PROFILES[0]
}

pub fn find(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.id == id)
}

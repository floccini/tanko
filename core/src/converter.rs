//! A interface própria para o conversor (ADR 0002, proposto). Trocar a
//! biblioteca mexe só aqui.

use std::{any::Any, path::Path};

use crate::Error;

pub trait Converter {
    /// Gera em `output` o Livro correspondente ao EPUB: um MOBI (formato
    /// antigo e KF8 no mesmo arquivo) ou, com `kf8_only`, um AZW3.
    fn convert(&self, epub: &Path, output: &Path, kf8_only: bool) -> Result<(), Error>;
}

/// A miniatura da Capa de um MOBI ou AZW3 e o nome com que o Kindle a procura.
/// `None` se o Livro não traz uma, como os gerados antes da versão 0.2.
pub fn thumbnail(book: &Path) -> Option<(String, Vec<u8>)> {
    let found =
        std::panic::catch_unwind(|| kindling::mobi_rewrite::extract_device_thumbnail(book).ok())
            .ok()??;
    let name = format!("thumbnail_{}_{}_portrait.jpg", found.asin, found.cde_type);
    Some((name, found.image))
}

pub struct KindlingMobi;

impl Converter for KindlingMobi {
    fn convert(&self, epub: &Path, output: &Path, kf8_only: bool) -> Result<(), Error> {
        // A biblioteca é nova: um pânico nela vira falha deste Livro, não do app.
        std::panic::catch_unwind(|| build(epub, output, kf8_only))
            .unwrap_or_else(|panic| Err(panic_message(&*panic)))
            .map_err(|detail| {
                if is_disk_full(&detail) {
                    Error::DiskFull
                } else {
                    Error::Converter { detail }
                }
            })
    }
}

/// A biblioteca só devolve texto; o do sistema para disco cheio vem junto.
fn is_disk_full(detail: &str) -> bool {
    let codes: &[i32] = if cfg!(windows) { &[39, 112] } else { &[28] };
    codes
        .iter()
        .any(|&code| detail.contains(&std::io::Error::from_raw_os_error(code).to_string()))
}

pub(crate) fn panic_message(panic: &(dyn Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "erro interno do conversor".into())
}

fn build(epub: &Path, output: &Path, kf8_only: bool) -> Result<(), String> {
    // Extrai ao lado do EPUB, que já está na área de trabalho deste Livro.
    let (dir, opf) = kindling::epub::extract_epub(epub).map_err(|e| e.to_string())?;
    let built = kindling::mobi::build_mobi(
        &opf,
        output,
        false, // no_compress
        false, // headwords_only
        None,  // srcs_data: não embute o EPUB, que duplicaria as imagens
        false, // include_cmet
        false, // no_hd_images: guarda o original quando passa de 128 KB
        false, // creator_tag
        kf8_only,
        // Com o tipo vai um identificador, que dá nome à miniatura da Capa.
        // "PDOC" (documento pessoal) não é procurado na loja nem apagado por ela.
        Some("PDOC"),
        false, // kindle_limits
        true,  // self_check
        false, // kindlegen_parity
        false, // strict_accents
        false, // fold_accents
        false, // force_user_fonts
    )
    .map_err(|e| e.to_string());
    kindling::epub::cleanup_temp_dir(&dir);
    built
}

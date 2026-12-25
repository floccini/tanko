//! A interface própria para o conversor (ADR 0002, proposto). Trocar a
//! biblioteca, ou o Formato padrão (ADR 0003, proposto), mexe só aqui.

use std::{any::Any, path::Path};

use crate::Error;

pub trait Converter {
    /// Extensão do Livro gerado.
    fn extension(&self) -> &'static str;

    /// Gera em `output` o Livro correspondente ao EPUB.
    fn convert(&self, epub: &Path, output: &Path) -> Result<(), Error>;
}

/// MOBI duplo (formato antigo e KF8 no mesmo arquivo).
pub struct KindlingMobi;

impl Converter for KindlingMobi {
    fn extension(&self) -> &'static str {
        "mobi"
    }

    fn convert(&self, epub: &Path, output: &Path) -> Result<(), Error> {
        // A biblioteca é nova: um pânico nela vira falha deste Livro, não do app.
        std::panic::catch_unwind(|| build(epub, output))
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

fn build(epub: &Path, output: &Path) -> Result<(), String> {
    // Extrai ao lado do EPUB, que já está na área de trabalho deste Livro.
    let (dir, opf) = kindling::epub::extract_epub(epub).map_err(|e| e.to_string())?;
    let built = kindling::mobi::build_mobi(
        &opf, output, false, // no_compress
        false, // headwords_only
        None,  // srcs_data: não embute o EPUB, que duplicaria as imagens
        false, // include_cmet
        false, // no_hd_images: guarda o original quando passa de 128 KB
        false, // creator_tag
        false, // kf8_only
        None,  // doc_type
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

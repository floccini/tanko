//! A interface própria para o conversor (ADR 0002, proposto). Trocar a
//! biblioteca mexe só aqui.

use std::{any::Any, panic::AssertUnwindSafe, path::Path};

use crate::Error;

pub trait Converter {
    /// Gera em `output` o Livro correspondente ao EPUB: um MOBI (formato
    /// antigo e KF8 no mesmo arquivo) ou, com `kf8_only`, um AZW3. Avisa em
    /// `on_image` quantas imagens do Livro já foram gravadas, e de quantas.
    fn convert(
        &self,
        epub: &Path,
        output: &Path,
        kf8_only: bool,
        on_image: &mut dyn FnMut(usize, usize),
    ) -> Result<(), Error>;
}

pub struct KindlingMobi;

impl Converter for KindlingMobi {
    fn convert(
        &self,
        epub: &Path,
        output: &Path,
        kf8_only: bool,
        on_image: &mut dyn FnMut(usize, usize),
    ) -> Result<(), Error> {
        // A biblioteca é nova: um pânico nela vira falha deste Livro, não do app.
        std::panic::catch_unwind(AssertUnwindSafe(|| build(epub, output, kf8_only, on_image)))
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

fn build(
    epub: &Path,
    output: &Path,
    kf8_only: bool,
    on_image: &mut dyn FnMut(usize, usize),
) -> Result<(), String> {
    // Extrai ao lado do EPUB, que já está na área de trabalho deste Livro.
    let (dir, opf) = kindling::epub::extract_epub(epub).map_err(|e| e.to_string())?;
    // Sem embutir o EPUB, que duplicaria as imagens; o original de quem passa
    // de 128 KB é guardado.
    let built = kindling::mobi::build_mobi_reporting(&opf, output, kf8_only, on_image)
        .map_err(|e| e.to_string());
    kindling::epub::cleanup_temp_dir(&dir);
    built
}

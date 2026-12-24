//! Protótipo descartável (issue #2): o mesmo mangá curto em MOBI, AZW3 e EPUB,
//! para decidir os ADRs 0002 e 0003 em um Paperwhite 2026.

mod epub;
mod pages;

use std::{error::Error, fs, path::Path};

fn kindle(epub_bytes: &[u8], output: &Path, kf8_only: bool) -> Result<(), Box<dyn Error>> {
    let input = output.with_extension("tmp.epub");
    fs::write(&input, epub_bytes)?;
    let (dir, opf) = kindling::epub::extract_epub(&input)?;
    let built = kindling::mobi::build_mobi(
        &opf, output, false, // no_compress
        false, // headwords_only
        None,  // srcs_data: não embute o EPUB, que duplicaria as imagens
        false, // include_cmet
        false, // no_hd_images: guarda o original quando passa de 128 KB
        false, // creator_tag
        kf8_only,
        None,  // doc_type: issue #21 do kindling, 501 pode esconder o botão de voltar
        false, // kindle_limits
        true,  // self_check
        false, // kindlegen_parity
        false, // strict_accents
        false, // fold_accents
        false, // force_user_fonts
    );
    kindling::epub::cleanup_temp_dir(&dir);
    fs::remove_file(&input)?;
    built
}

fn main() -> Result<(), Box<dyn Error>> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "saida".into());
    let out = Path::new(&out);
    fs::create_dir_all(out)?;
    let pages = pages::all();
    for (i, page) in pages.iter().enumerate() {
        println!("imagem {i}: {} KB", page.jpeg.len() / 1024);
        // Fora a Página pesada, nada pode ser recomprimido pelo conversor:
        // os três Formatos precisam levar exatamente as mesmas imagens.
        assert_eq!(
            page.jpeg.len() > pages::KINDLING_LIMIT,
            page.heavy,
            "imagem {i}"
        );
    }

    for (format, extension) in [("MOBI", "mobi"), ("AZW3", "azw3"), ("EPUB", "epub")] {
        // Título e identificador próprios: os três convivem na biblioteca.
        let title = format!("Teste {format} - Tankō");
        let book = epub::build(&pages, &title, &format!("urn:tanko:prototipo:{extension}"))?;
        let path = out.join(format!("tanko-teste-{extension}.{extension}"));
        if extension == "epub" {
            fs::write(&path, book)?;
        } else {
            kindle(&book, &path, extension == "azw3")?;
        }
        println!(
            "{}: {} KB",
            path.display(),
            fs::metadata(&path)?.len() / 1024
        );
    }
    Ok(())
}

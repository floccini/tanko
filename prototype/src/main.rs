//! Protótipo descartável (issue #2): o mesmo mangá curto em MOBI, AZW3 e EPUB,
//! para decidir os ADRs 0002 e 0003. O alvo é o Paperwhite 2026; há cópias
//! para os Paperwhites anteriores, para testar enquanto ele não é o aparelho à mão.

mod epub;
mod pages;

use pages::Screen;
use std::{error::Error, fs, path::Path};

/// Marca no nome do arquivo, marca no título e tela.
const DEVICES: [(&str, &str, Screen); 3] = [
    // Paperwhite 2026 (número do KCC, a confirmar no aparelho).
    ("", "", Screen { w: 1272, h: 1696 }),
    // 10ª geração (6", micro-USB).
    ("pw10-", " PW10", Screen { w: 1072, h: 1448 }),
    // 11ª geração (6,8", USB-C).
    ("pw11-", " PW11", Screen { w: 1236, h: 1648 }),
];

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
    for (tag, label, screen) in DEVICES {
        let pages = pages::all(screen);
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
            let title = format!("Teste {format}{label} - Tankō");
            let book = epub::build(
                &pages,
                screen,
                &title,
                &format!("urn:tanko:prototipo:{tag}{extension}"),
            )?;
            let path = out.join(format!("tanko-teste-{tag}{extension}.{extension}"));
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
    }
    Ok(())
}

mod support;

use std::path::PathBuf;

use image::ImageFormat;
use support::{Sandbox, add, convert_answering, image, jpeg, read_mobi, without_density};
use tanko_core::{Choice, Error, Event};

/// O JPEG de [`jpeg`] como ele deve aparecer no Livro.
fn page(shade: u8) -> Vec<u8> {
    without_density(&jpeg(shade))
}

fn book(events: &[Event]) -> PathBuf {
    match events.last() {
        Some(Event::Completed { book, .. }) => book.clone(),
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

fn failure(events: &[Event]) -> Error {
    match events.last() {
        Some(Event::Failed { error, .. }) => error.clone(),
        other => panic!("esperava uma falha, veio {other:?}"),
    }
}

#[test]
fn a_cbz_becomes_a_right_to_left_fixed_layout_mobi() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "Meu Mangá & Cia v01.cbz",
        &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(90))],
    );

    let path = book(&sandbox.convert(&source));

    assert_eq!(path, sandbox.books().join("Meu Mangá & Cia v01.mobi"));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.title, "Meu Mangá & Cia v01");
    assert!(mobi.fixed_layout);
    assert_eq!(mobi.page_progression, "rtl");
    assert_eq!(mobi.cover, page(10));
    assert_eq!(mobi.pages, [page(10), page(90)]);
}

#[test]
fn pages_follow_natural_order_and_other_files_are_ignored() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "ordem.cbz",
        &[
            ("cap 10/1.jpg", jpeg(200)),
            ("cap 2/10.jpg", jpeg(150)),
            ("cap 2/2.JPG", jpeg(100)),
            ("cap 2/010b.jpg", jpeg(170)),
            ("cap 2/1.jpeg", jpeg(50)),
            ("ComicInfo.xml", b"<ComicInfo/>".to_vec()),
            ("Thumbs.db", b"lixo".to_vec()),
            ("__MACOSX/cap 2/._1.jpg", b"lixo".to_vec()),
            (".oculta.jpg", b"lixo".to_vec()),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(
        mobi.pages,
        [page(50), page(100), page(150), page(170), page(200)]
    );
}

#[test]
fn other_image_types_enter_as_jpeg() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "tipos.cbz",
        &[
            ("1.png", image(40, 60, 80, ImageFormat::Png)),
            ("2.webp", image(80, 60, 80, ImageFormat::WebP)),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(mobi.pages.len(), 2);
    for page in &mobi.pages {
        assert_eq!(image::guess_format(page).unwrap(), ImageFormat::Jpeg);
    }
}

#[test]
fn a_large_double_page_still_converts() {
    // Ruído não comprime: passa do limite de 128 KB por imagem da biblioteca.
    let mut state = 1u32;
    let noise = image::RgbImage::from_fn(1600, 1200, |_, _| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        image::Rgb([(state >> 24) as u8; 3])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    noise.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("grande.cbz", &[("1.jpg", data.into_inner())]);

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(mobi.pages.len(), 1);
}

#[test]
fn progress_is_reported_until_completion() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("p.cbz", &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(20))]);

    let events = sandbox.convert(&source);

    let path = sandbox.books().join("p.mobi");
    assert_eq!(
        events,
        [
            Event::Started { id: 1 },
            Event::Progress {
                id: 1,
                done: 1,
                total: 3
            },
            Event::Progress {
                id: 1,
                done: 2,
                total: 3
            },
            Event::Progress {
                id: 1,
                done: 3,
                total: 3
            },
            Event::Completed { id: 1, book: path },
        ]
    );
}

#[test]
fn the_source_stays_byte_for_byte_identical() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("intacta.cbz", &[("1.jpg", jpeg(10))]);
    let before = std::fs::read(&source).unwrap();

    book(&sandbox.convert(&source));

    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
fn an_existing_book_is_never_overwritten_and_nothing_partial_is_left() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("n.cbz", &[("1.jpg", jpeg(10))]);
    let first = book(&sandbox.convert(&source));
    std::fs::write(&first, b"do usuario").unwrap();

    let core = sandbox.core();
    add(&core, &[&source]);
    let second = book(&convert_answering(&core, |_| (Choice::KeepBoth, false)));

    assert_eq!(second, sandbox.books().join("n (2).mobi"));
    assert_eq!(std::fs::read(&first).unwrap(), b"do usuario");
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["n (2).mobi", "n.mobi"]
    );
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn internal_paths_cannot_write_outside_the_work_area() {
    let sandbox = Sandbox::new();
    let outside = sandbox.dir.path().join("fora.jpg");
    let absolute = outside.to_string_lossy().into_owned();
    let source = sandbox.cbz(
        "malicioso.cbz",
        &[
            ("../../fora.jpg", jpeg(10)),
            ("..\\..\\fora.jpg", jpeg(20)),
            (absolute.as_str(), jpeg(30)),
        ],
    );

    book(&sandbox.convert(&source));

    assert!(!outside.exists());
    assert_eq!(
        Sandbox::files_in(sandbox.dir.path()),
        ["livros", "malicioso.cbz", "trabalho"]
    );
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn a_source_that_cannot_become_a_book_says_why_and_leaves_nothing() {
    let sandbox = Sandbox::new();
    let missing = sandbox.dir.path().join("sumiu.cbz");
    let pdf = sandbox.dir.path().join("a.pdf");
    std::fs::write(&pdf, b"%PDF").unwrap();
    let broken = sandbox.dir.path().join("quebrado.cbz");
    std::fs::write(&broken, b"isto nao e um zip").unwrap();
    let empty = sandbox.cbz("vazio.cbz", &[("leia.txt", b"oi".to_vec())]);
    let gif = sandbox.cbz(
        "gif.cbz",
        &[("1.jpg", jpeg(1)), ("2.gif", b"GIF89a".to_vec())],
    );
    let corrupt = sandbox.cbz(
        "ruim.cbz",
        &[("1.jpg", jpeg(1)), ("2.jpg", jpeg(2)[..40].to_vec())],
    );

    let why = |source: &std::path::Path| failure(&sandbox.convert(source));

    assert_eq!(why(&missing), Error::SourceNotFound);
    assert_eq!(why(&pdf), Error::UnsupportedSource);
    assert!(matches!(why(&broken), Error::UnreadableSource { .. }));
    assert_eq!(why(&empty), Error::NoImages);
    assert_eq!(
        why(&gif),
        Error::UnsupportedImage {
            name: "2.gif".into()
        }
    );
    assert_eq!(
        why(&corrupt),
        Error::CorruptImage {
            name: "2.jpg".into()
        }
    );
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

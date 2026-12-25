//! O pacote é reconhecido pelo conteúdo: um 7z ou um RAR muitas vezes chega
//! com o nome de .cbz.

mod support;

use std::path::Path;

use support::{Sandbox, add, jpeg, read_mobi, run, without_density};
use tanko_core::{Command, Error, Event};

fn page(shade: u8) -> Vec<u8> {
    without_density(&jpeg(shade))
}

fn mobi_pages(events: &[Event]) -> Vec<Vec<u8>> {
    match events.last() {
        Some(Event::Completed { book, .. }) => read_mobi(book).pages,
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
fn a_7z_becomes_a_book_whatever_its_name_says() {
    for name in ["um.cbz", "dois.cb7", "três.7z", "quatro.ZIP"] {
        for solid in [true, false] {
            let sandbox = Sandbox::original();
            // Guardadas fora de ordem, como o compactador quiser.
            let source = sandbox.seven_z(
                name,
                &[
                    ("Obra/10.jpg", jpeg(200)),
                    ("Obra/1.jpg", jpeg(10)),
                    ("Obra/leia.txt", b"oi".to_vec()),
                    ("__MACOSX/Obra/1.jpg", jpeg(1)),
                    ("Obra/2.jpg", jpeg(90)),
                ],
                solid,
            );

            let pages = mobi_pages(&sandbox.convert(&source));

            assert_eq!(pages, [page(10), page(90), page(200)], "{name} {solid}");
        }
    }
}

#[test]
fn a_7z_shows_its_images_and_cover_before_converting() {
    let sandbox = Sandbox::original();
    let source = sandbox.seven_z("a.cbz", &[("2.jpg", jpeg(90)), ("1.jpg", jpeg(10))], true);
    let core = sandbox.core();
    add(&core, &[&source]);

    let images = run(&core, Command::ListImages { id: 1 });
    let [Event::Images { images, .. }] = &images[..] else {
        panic!("esperava as imagens, veio {images:?}");
    };
    let names: Vec<&str> = images.iter().map(|image| image.name.as_str()).collect();
    assert_eq!(names, ["1.jpg", "2.jpg"]);
    let cover = run(&core, Command::Thumbnail { id: 1, cover: None });
    assert!(matches!(&cover[..], [Event::Thumbnail { .. }]), "{cover:?}");
}

#[test]
fn a_rar_is_named_as_such() {
    for name in ["a.cbz", "b.cbr", "c.rar"] {
        let sandbox = Sandbox::new();
        let source = sandbox.file(name, b"Rar!\x1a\x07\x01\x00resto");

        assert_eq!(failure(&sandbox.convert(&source)), Error::RarArchive);
    }
}

#[test]
fn a_7z_with_a_password_says_so() {
    for name in ["senha.7z", "senha-cabecalho.7z"] {
        let sandbox = Sandbox::new();
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);

        let error = failure(&sandbox.convert(&source));

        assert_eq!(error, Error::PasswordProtected, "{name}");
    }
}

#[test]
fn a_cut_off_7z_is_unreadable() {
    let sandbox = Sandbox::new();
    let whole = sandbox.seven_z("a.cbz", &[("1.jpg", jpeg(10))], true);
    let bytes = std::fs::read(&whole).unwrap();
    let source = sandbox.file("cortado.cbz", &bytes[..bytes.len() / 2]);

    let error = failure(&sandbox.convert(&source));

    assert!(matches!(error, Error::UnreadableSource { .. }), "{error:?}");
}

#[test]
fn a_folder_of_7z_files_gives_one_book_each() {
    let sandbox = Sandbox::new();
    std::fs::create_dir(sandbox.dir.path().join("obra")).unwrap();
    sandbox.seven_z("obra/c1.cb7", &[("1.jpg", jpeg(10))], true);
    sandbox.seven_z("obra/c2.7z", &[("1.jpg", jpeg(90))], true);
    let core = sandbox.core();

    add(&core, &[&sandbox.dir.path().join("obra")]);
    let events = run(&core, Command::ListImages { id: 2 });

    assert!(matches!(&events[..], [Event::Images { .. }]), "{events:?}");
}

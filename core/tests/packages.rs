//! O pacote é reconhecido pelo conteúdo: um 7z ou um RAR muitas vezes chega
//! com o nome de .cbz.

mod support;

use std::path::{Path, PathBuf};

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
    // Depois do Livro ainda pode vir a porcentagem da conversão.
    let overall = |e: &&Event| matches!(e, Event::Overall { .. });
    match events.iter().rev().find(|e| !overall(e)) {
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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

// Os RAR de `fixtures/rar` foram feitos com o `rar` 5.50: `-ma4` e `-ma5`.

#[test]
fn a_rar4_or_rar5_becomes_a_book_whatever_its_name_says() {
    for archive in ["solido4", "solido5", "solto4", "solto5"] {
        for name in ["a.rar", "b.cbr", "Mangá três.cbz"] {
            let sandbox = Sandbox::original();
            let bytes = std::fs::read(fixture(&format!("rar/{archive}.rar"))).unwrap();
            let source = sandbox.file(name, &bytes);

            let pages = mobi_pages(&sandbox.convert(&source));

            assert_eq!(pages, [page(10), page(90), page(200)], "{archive} {name}");
        }
    }
}

#[test]
fn a_rar_keeps_its_folders_as_chapters() {
    let sandbox = Sandbox::original();
    let source = fixture("rar/capitulos.rar");
    let core = sandbox.core();
    add(&core, &[&source]);

    let images = run(&core, Command::ListImages { id: 1 });
    let cover = run(&core, Command::Thumbnail { id: 1, cover: None });

    let [Event::Images { images, .. }] = &images[..] else {
        panic!("esperava as imagens, veio {images:?}");
    };
    let names: Vec<&str> = images.iter().map(|image| image.name.as_str()).collect();
    assert_eq!(names, ["Capítulo/1.jpg", "Extra/1.jpg"]);
    assert!(matches!(&cover[..], [Event::Thumbnail { .. }]), "{cover:?}");
}

#[test]
fn a_rar_with_a_password_or_split_in_parts_says_so() {
    for version in [4, 5] {
        let sandbox = Sandbox::new();
        let why = |name: String| failure(&sandbox.convert(&fixture(&name)));

        for name in ["senha", "senha-cabecalho"] {
            let error = why(format!("rar/{name}{version}.rar"));
            assert_eq!(error, Error::PasswordProtected, "{name}{version}");
        }
        for part in [1, 2] {
            let error = why(format!("rar/dividido{version}.part{part}.rar"));
            assert_eq!(error, Error::SplitArchive, "{version} parte {part}");
        }
    }
}

#[test]
fn a_damaged_image_in_a_rar_does_not_take_the_others_with_it() {
    let sandbox = Sandbox::original();
    let mut bytes = std::fs::read(fixture("rar/solto5.rar")).unwrap();
    // O meio do pacote cai nos dados da segunda imagem.
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xFF;
    let source = sandbox.file("ruim.cbr", &bytes);

    let error = failure(&sandbox.convert(&source));

    let Error::CorruptImages { names } = &error else {
        panic!("esperava imagens corrompidas, veio {error:?}");
    };
    assert_eq!(names.len(), 1, "{names:?}");
}

#[test]
fn a_7z_with_a_password_says_so() {
    for name in ["senha.7z", "senha-cabecalho.7z"] {
        let sandbox = Sandbox::new();
        let source = fixture(name);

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

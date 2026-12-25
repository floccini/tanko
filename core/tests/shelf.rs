//! Pasta com vários Livros: a prévia e a escolha de juntar ao adicionar.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
};

use support::{Sandbox, jpeg, run};
use tanko_core::{Command, Core, Event, Shelf};

/// Uma pasta com três capítulos, e um tom em cada.
fn folder(sandbox: &Sandbox) -> PathBuf {
    let folder = sandbox.dir.path().join("Akira");
    fs::create_dir(&folder).unwrap();
    for (name, shade) in [("10", 70), ("1", 10), ("2", 40)] {
        let cbz = sandbox.cbz(
            &format!("Akira - Capítulo {name}.cbz"),
            &[("1.jpg", jpeg(shade))],
        );
        fs::rename(&cbz, folder.join(cbz.file_name().unwrap())).unwrap();
    }
    folder
}

fn inspect(core: &Core, sources: &[&Path]) -> (Vec<Shelf>, Vec<(usize, Option<String>)>) {
    let sources = sources.iter().map(|s| s.to_path_buf()).collect();
    let mut events = run(core, Command::Inspect { sources }).into_iter();
    let Some(Event::Inspected { folders }) = events.next() else {
        panic!("sem resposta");
    };
    let covers = events
        .map(|event| match event {
            Event::ShelfCover { book, jpeg, .. } => (book, jpeg),
            other => panic!("inesperado: {other:?}"),
        })
        .collect();
    (folders, covers)
}

#[test]
fn a_folder_with_several_books_is_shown_before_it_is_added() {
    let sandbox = Sandbox::original();
    let folder = folder(&sandbox);
    let core = sandbox.core();

    let (folders, covers) = inspect(&core, &[&folder]);

    let [shelf] = folders.as_slice() else {
        panic!("{folders:?}");
    };
    assert_eq!(shelf.folder, folder);
    assert_eq!(shelf.books.len(), 3);
    assert_eq!(
        shelf.joined.chapters,
        [0, 1, 2],
        "os capítulos seguem os nomes: {shelf:?}"
    );
    assert!(shelf.books[2].contains("10"), "{shelf:?}");
    assert_eq!(covers.iter().map(|c| c.0).collect::<Vec<_>>(), [0, 1, 2]);
    assert!(covers.iter().all(|c| c.1.is_some()));
    assert_ne!(covers[0].1, covers[1].1, "cada Livro com a sua imagem");
    // Nada entrou na Fila.
    assert!(run(&sandbox.core(), Command::Restore).is_empty());
}

#[test]
fn the_preview_announces_what_adding_joined_produces() {
    let sandbox = Sandbox::original();
    let folder = folder(&sandbox);
    let core = sandbox.core();
    let (folders, _) = inspect(&core, &[&folder]);

    let events = run(
        &core,
        Command::Add {
            sources: vec![folder],
            join: true,
        },
    );

    // Os Livros separados nunca aparecem, nem por um instante.
    assert!(
        !events.iter().any(|e| matches!(e, Event::Added { .. })),
        "{events:?}"
    );
    let joined: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Joined { info, .. } => Some(info),
            _ => None,
        })
        .collect();
    let [info] = joined.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(info.name, folders[0].joined.name);
    let parts: Vec<&str> = info.parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(parts, folders[0].books);
    // Na próxima sessão é um Livro só.
    let restored = run(&sandbox.core(), Command::Restore);
    let added = restored.iter().filter(|e| matches!(e, Event::Added { .. }));
    assert_eq!(added.count(), 1, "{restored:?}");
}

#[test]
fn a_single_book_is_neither_asked_about_nor_joined() {
    let sandbox = Sandbox::original();
    let images = sandbox.dir.path().join("Só imagens");
    fs::create_dir(&images).unwrap();
    fs::write(images.join("1.jpg"), jpeg(10)).unwrap();
    fs::write(images.join("2.jpg"), jpeg(30)).unwrap();
    let loose = sandbox.cbz("Solto.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();

    let (folders, covers) = inspect(&core, &[&images, &loose]);
    assert!(folders.is_empty() && covers.is_empty());

    let events = run(
        &core,
        Command::Add {
            sources: vec![images],
            join: true,
        },
    );
    assert!(
        matches!(events.as_slice(), [Event::Added { .. }]),
        "{events:?}"
    );
}

#[test]
fn an_unreadable_file_in_the_folder_has_no_image() {
    let sandbox = Sandbox::original();
    let folder = folder(&sandbox);
    fs::write(folder.join("Akira - Capítulo 3.cbz"), b"estragado").unwrap();

    let (folders, covers) = inspect(&sandbox.core(), &[&folder]);

    assert_eq!(folders[0].books.len(), 4);
    assert_eq!(covers.iter().filter(|c| c.1.is_none()).count(), 1);
}

//! O EPUB grande demais para o Send to Kindle, gravado em Partes.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
};

use support::{Sandbox, add, jpeg, read_epub, read_mobi, run};
use tanko_core::{Choice, Command, Core, Event, Format, SendToKindle};

/// Limite pequeno: cabem três imagens de [`heavy`] em cada Parte.
const LIMIT: u64 = 450_000;

/// Um JPEG que ocupa 100 KB. No Perfil Original o que sobra depois do fim da
/// imagem vai junto.
fn heavy(shade: u8) -> Vec<u8> {
    let mut data = jpeg(shade);
    data.resize(100_000, 0);
    data
}

fn core(sandbox: &Sandbox) -> Core {
    sandbox.core().with_send_to_kindle_limit(LIMIT)
}

/// Uma Fonte com os Capítulos dados pelo número de imagens de cada um. Os tons
/// crescem na ordem de leitura.
fn book(sandbox: &Sandbox, chapters: &[usize]) -> PathBuf {
    let mut shade = 0;
    let mut entries = Vec::new();
    for (chapter, &images) in chapters.iter().enumerate() {
        for image in 0..images {
            shade += 20;
            entries.push((format!("c{}/{image}.jpg", chapter + 1), heavy(shade)));
        }
    }
    let entries: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    sandbox.cbz("Obra.cbz", &entries)
}

/// Converte a Fonte para EPUB, respondendo aos conflitos com `choice`.
fn convert(core: &Core, source: &Path, choice: Choice) -> Vec<Event> {
    add(core, &[source]);
    let mut events = Vec::new();
    let format = Format::Epub;
    core.execute(Command::ConvertQueue { format }, |event| {
        if let Event::Conflict { id, .. } = event {
            let apply_to_all = false;
            run(
                core,
                Command::ResolveConflict {
                    id,
                    choice,
                    apply_to_all,
                },
            );
        }
        events.push(event);
    });
    events
}

fn completed(events: &[Event]) -> (Vec<PathBuf>, Option<SendToKindle>) {
    match events.last() {
        Some(Event::Completed {
            book,
            book_parts,
            send_to_kindle,
            ..
        }) => {
            let files = if book_parts.is_empty() {
                vec![book.clone()]
            } else {
                assert_eq!(*book, book_parts[0]);
                book_parts.clone()
            };
            (files, *send_to_kindle)
        }
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

/// As imagens de cada Parte, pelo tom com que foram geradas.
fn shades(files: &[PathBuf]) -> Vec<Vec<u8>> {
    files
        .iter()
        .map(|file| {
            read_epub(file)
                .pages
                .iter()
                .map(|page| {
                    let shade = image::load_from_memory(page).unwrap().to_luma8()[(0, 0)];
                    // O JPEG erra o tom por pouco.
                    (u16::from(shade.0[0]) + 10) as u8 / 20 * 20
                })
                .collect()
        })
        .collect()
}

fn chapters(file: &Path) -> Vec<(String, usize)> {
    read_epub(file).chapters
}

#[test]
fn the_cut_falls_between_chapters_and_the_parts_are_numbered() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2, 2]);

    let (files, verdict) = completed(&convert(&core(&sandbox), &source, Choice::Skip));

    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        [
            "Obra (1 de 3).epub",
            "Obra (2 de 3).epub",
            "Obra (3 de 3).epub"
        ]
    );
    assert_eq!(verdict, Some(SendToKindle::Accepted));
    assert_eq!(shades(&files), [vec![20, 40], vec![60, 80], vec![100, 120]]);
    let cover = read_epub(&files[0]).cover;
    for (index, file) in files.iter().enumerate() {
        let part = read_epub(file);
        assert_eq!(part.title, format!("Obra ({}/3)", index + 1));
        assert_eq!(part.cover, cover);
        assert_eq!(chapters(file), [(format!("c{}", index + 1), 0)]);
        assert!(fs::metadata(file).unwrap().len() <= LIMIT);
    }
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn only_a_chapter_over_the_limit_on_its_own_is_cut() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[1, 5, 1]);

    let (files, _) = completed(&convert(&core(&sandbox), &source, Choice::Skip));

    assert_eq!(
        shades(&files),
        [vec![20], vec![40, 60, 80], vec![100, 120, 140]]
    );
    // A Parte que começa no meio de um Capítulo o mantém no índice.
    assert_eq!(chapters(&files[1]), [("c2".into(), 0)]);
    assert_eq!(chapters(&files[2]), [("c2".into(), 0), ("c3".into(), 2)]);
    for file in &files {
        assert!(fs::metadata(file).unwrap().len() <= LIMIT);
    }
}

#[test]
fn a_book_that_fits_is_one_file_without_numbering() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[3]);

    let (files, _) = completed(&convert(&core(&sandbox), &source, Choice::Skip));

    assert_eq!(files, [sandbox.books().join("Obra.epub")]);
    assert_eq!(read_epub(&files[0]).title, "Obra");
}

#[test]
fn mobi_stays_in_one_file() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[3, 3]);
    let core = core(&sandbox);
    add(&core, &[&source]);

    let format = Format::Mobi;
    let (files, _) = completed(&run(&core, Command::ConvertQueue { format }));

    assert_eq!(files, [sandbox.books().join("Obra.mobi")]);
    assert_eq!(read_mobi(&files[0]).pages.len(), 6);
}

/// Um Livro antigo, inteiro ou em Partes, no lugar do que vai sair.
fn old(sandbox: &Sandbox, names: &[&str]) {
    for name in names {
        sandbox.file(&format!("livros/{name}"), b"antigo");
    }
}

fn asked(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Conflict { .. }))
        .count()
}

#[test]
fn replacing_takes_the_whole_old_set_away() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2]);
    old(
        &sandbox,
        &["Obra.epub", "Obra (3 de 4).epub", "Outra (1 de 2).epub"],
    );

    let events = convert(&core(&sandbox), &source, Choice::Replace);

    assert_eq!(asked(&events), 1);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        [
            "Obra (1 de 2).epub",
            "Obra (2 de 2).epub",
            "Outra (1 de 2).epub"
        ]
    );
}

#[test]
fn keeping_both_names_the_whole_new_set_apart() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2]);
    old(&sandbox, &["Obra (2 de 3).epub"]);

    let events = convert(&core(&sandbox), &source, Choice::KeepBoth);

    assert_eq!(asked(&events), 1);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        [
            "Obra (2 de 3).epub",
            "Obra (2) (1 de 2).epub",
            "Obra (2) (2 de 2).epub"
        ]
    );
}

#[test]
fn skipping_writes_no_part() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2]);
    old(&sandbox, &["Obra (1 de 2).epub"]);

    let events = convert(&core(&sandbox), &source, Choice::Skip);

    assert!(matches!(events.last(), Some(Event::Skipped { .. })));
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["Obra (1 de 2).epub"]);
}

#[test]
fn a_part_that_cannot_be_written_leaves_the_folder_as_it_was() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2, 2]);
    old(&sandbox, &["Obra (1 de 3).epub"]);
    // Uma pasta no lugar da segunda Parte impede a gravação dela.
    fs::create_dir(sandbox.books().join("Obra (2 de 3).epub")).unwrap();

    let events = convert(&core(&sandbox), &source, Choice::Replace);

    assert!(matches!(events.last(), Some(Event::Failed { .. })));
    let books = sandbox.books();
    assert_eq!(
        Sandbox::files_in(&books),
        ["Obra (1 de 3).epub", "Obra (2 de 3).epub"]
    );
    assert_eq!(
        fs::read(books.join("Obra (1 de 3).epub")).unwrap(),
        b"antigo"
    );
}

#[test]
fn the_parts_are_still_known_after_reopening() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2]);
    let (files, _) = completed(&convert(&core(&sandbox), &source, Choice::Skip));

    let events = sandbox.execute(Command::Restore);

    assert_eq!(completed(&events).0, files);
}

#[test]
fn the_queue_says_how_many_parts_will_come_out() {
    let sandbox = Sandbox::original();
    let source = book(&sandbox, &[2, 2, 2]);
    let core = core(&sandbox);
    add(&core, &[&source]);

    let events = run(&core, Command::EstimateEpub { id: 1 });

    let [Event::EpubEstimate { estimate, .. }] = events.as_slice() else {
        panic!("esperava a estimativa, veio {events:?}");
    };
    assert_eq!(estimate.unwrap().parts, 3);
}

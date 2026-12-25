//! Envio ao Calibre, com uma pasta no lugar da de adição automática dele.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
};

use support::{Sandbox, add, image, jpeg, run};
use tanko_core::{BookId, Command, Core, Error, Event, Format};

fn watched(sandbox: &Sandbox) -> PathBuf {
    sandbox.dir.path().join("calibre")
}

fn set_folder(core: &Core, folder: Option<PathBuf>) -> Event {
    run(core, Command::SetCalibreFolder { folder }).remove(0)
}

/// Um núcleo com a pasta do Calibre já escolhida.
fn core(sandbox: &Sandbox) -> Core {
    fs::create_dir_all(watched(sandbox)).unwrap();
    let core = sandbox.core();
    let chosen = set_folder(&core, Some(watched(sandbox)));
    assert!(matches!(chosen, Event::Settings { .. }), "{chosen:?}");
    core
}

/// Põe um Livro por nome nos Concluídos; devolve os ids e os arquivos.
fn convert(
    core: &Core,
    sandbox: &Sandbox,
    names: &[&str],
    format: Format,
) -> Vec<(BookId, PathBuf)> {
    let sources: Vec<PathBuf> = names
        .iter()
        .enumerate()
        .map(|(i, name)| sandbox.cbz(&format!("{name}.cbz"), &[("1.jpg", jpeg(40 + i as u8))]))
        .collect();
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    add(core, &sources);
    run(core, Command::ConvertQueue { format })
        .into_iter()
        .filter_map(|event| match event {
            Event::Completed { id, book, .. } => Some((id, book)),
            _ => None,
        })
        .collect()
}

fn send(core: &Core, books: &[(BookId, PathBuf)]) -> Vec<Event> {
    let ids = books.iter().map(|(id, _)| *id).collect();
    run(core, Command::SendToCalibre { ids })
}

fn delivered(sandbox: &Sandbox) -> Vec<String> {
    Sandbox::files_in(&watched(sandbox))
}

#[test]
fn each_book_is_copied_as_it_is_and_stays_in_the_books_folder() {
    for format in [Format::Mobi, Format::Azw3, Format::Epub] {
        let sandbox = Sandbox::new();
        let core = core(&sandbox);
        let books = convert(&core, &sandbox, &["Um", "Dois"], format);

        let events = send(&core, &books);

        assert_eq!(
            events,
            [
                Event::CalibreSent { id: books[0].0 },
                Event::CalibreSent { id: books[1].0 },
                Event::CalibreFinished { sent: 2 },
            ]
        );
        assert_eq!(delivered(&sandbox).len(), 2);
        for (_, book) in &books {
            let copy = watched(&sandbox).join(book.file_name().unwrap());
            assert_eq!(fs::read(copy).unwrap(), fs::read(book).unwrap());
        }
    }
}

#[test]
fn sending_again_before_calibre_takes_it_leaves_one_file() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);

    send(&core, &books);
    send(&core, &books);

    assert_eq!(delivered(&sandbox), ["Um.mobi"]);
}

#[test]
fn a_book_in_parts_sends_all_of_them() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox).with_send_to_kindle_limit(12_000);
    let pages: Vec<(String, Vec<u8>)> = (0..12)
        .map(|i| {
            (
                format!("{i:02}.png"),
                image(10 * i, 300, 400, image::ImageFormat::Png),
            )
        })
        .collect();
    let pages: Vec<(&str, Vec<u8>)> = pages
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    add(&core, &[&sandbox.cbz("Longo.cbz", &pages)]);
    let completed = run(
        &core,
        Command::ConvertQueue {
            format: Format::Epub,
        },
    );
    let (id, parts) = completed
        .into_iter()
        .find_map(|event| match event {
            Event::Completed { id, book_parts, .. } => Some((id, book_parts)),
            _ => None,
        })
        .unwrap();
    assert!(parts.len() > 1, "{parts:?}");

    run(&core, Command::SendToCalibre { ids: vec![id] });

    assert_eq!(delivered(&sandbox).len(), parts.len());
}

#[test]
fn without_a_chosen_folder_nothing_is_sent() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);

    assert_eq!(
        send(&core, &books),
        [Event::Rejected {
            error: Error::NoCalibreFolder
        }]
    );
}

#[test]
fn the_chosen_folder_is_remembered_and_can_be_forgotten() {
    let sandbox = Sandbox::new();
    drop(core(&sandbox));
    let chosen = |events: Vec<Event>| match &events[..] {
        [Event::Settings { settings, .. }] => settings.calibre_folder.clone(),
        other => panic!("{other:?}"),
    };

    assert_eq!(
        chosen(sandbox.execute(Command::LoadSettings)),
        Some(watched(&sandbox))
    );
    set_folder(&sandbox.core(), None);
    assert_eq!(chosen(sandbox.execute(Command::LoadSettings)), None);
}

#[test]
fn a_folder_that_vanished_fails_each_book_with_its_name() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);
    fs::remove_dir(watched(&sandbox)).unwrap();

    assert_eq!(
        send(&core, &books),
        [
            Event::CalibreFailed {
                id: books[0].0,
                error: Error::FolderNotFound {
                    folder: watched(&sandbox).display().to_string()
                }
            },
            Event::CalibreFinished { sent: 0 },
        ]
    );
}

#[test]
fn a_book_deleted_from_the_folder_is_reported_and_leaves_nothing_behind() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);
    fs::remove_file(&books[0].1).unwrap();

    let events = send(&core, &books);

    assert_eq!(
        events[0],
        Event::CalibreFailed {
            id: books[0].0,
            error: Error::BookNotFound
        }
    );
    assert!(delivered(&sandbox).is_empty());
}

#[test]
fn the_books_folder_is_never_the_calibre_folder() {
    let rejected = Event::Rejected {
        error: Error::CalibreFolderIsDestination,
    };
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);

    // Calibre apagaria os Livros: nem de um jeito, nem do outro.
    assert_eq!(set_folder(&core, Some(sandbox.books())), rejected);
    let folder = Some(watched(&sandbox));
    assert_eq!(run(&core, Command::SetDestination { folder }), [rejected]);

    // Um Livro que já está na pasta escolhida depois também fica onde está.
    let elsewhere = sandbox.dir.path().join("outra");
    fs::create_dir_all(&elsewhere).unwrap();
    let folder = Some(elsewhere);
    run(&core, Command::SetDestination { folder });
    set_folder(&core, Some(sandbox.books()));
    assert_eq!(
        send(&core, &books)[0],
        Event::CalibreFailed {
            id: books[0].0,
            error: Error::CalibreFolderIsDestination
        }
    );
    assert!(books[0].1.exists());
}

#[test]
fn an_interrupted_copy_is_cleaned_up_when_the_app_reopens() {
    let sandbox = Sandbox::new();
    drop(core(&sandbox));
    fs::write(watched(&sandbox).join(".tanko-1-0.tmp"), "metade").unwrap();

    sandbox.execute(Command::Restore);

    assert!(delivered(&sandbox).is_empty());
}

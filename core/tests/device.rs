//! Envio por cabo, com um Kindle simulado em uma pasta.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
};

use support::{Sandbox, add, jpeg, run};
use tanko_core::{BookId, Choice, Command, Core, Error, Event, Format, Usb, Volume};

/// A pasta que faz de Kindle: ligado enquanto ela existir com a estrutura.
struct Simulated {
    root: PathBuf,
    free: u64,
}

impl Usb for Simulated {
    fn volumes(&self) -> Vec<Volume> {
        vec![Volume {
            root: self.root.clone(),
            free: self.free,
        }]
    }
}

fn kindle(sandbox: &Sandbox) -> PathBuf {
    sandbox.dir.path().join("kindle")
}

fn plug(sandbox: &Sandbox) {
    fs::create_dir_all(kindle(sandbox).join("documents")).unwrap();
    fs::create_dir_all(kindle(sandbox).join("system")).unwrap();
}

fn core_with_space(sandbox: &Sandbox, free: u64) -> Core {
    sandbox.core().with_usb(Simulated {
        root: kindle(sandbox),
        free,
    })
}

fn core(sandbox: &Sandbox) -> Core {
    core_with_space(sandbox, u64::MAX)
}

/// Põe um Livro por nome nos Concluídos, no Formato pedido.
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

fn ids(books: &[(BookId, PathBuf)]) -> Vec<BookId> {
    books.iter().map(|(id, _)| *id).collect()
}

fn send(core: &Core, books: &[(BookId, PathBuf)]) -> Vec<Event> {
    run(core, Command::SendByCable { ids: ids(books) })
}

/// Envia respondendo a cada conflito com `(escolha, aplicar a todos)`; devolve
/// também quantas vezes perguntou.
fn send_answering(
    core: &Core,
    books: &[(BookId, PathBuf)],
    answer: (Choice, bool),
) -> (Vec<Event>, usize) {
    let (mut events, mut asked) = (Vec::new(), 0);
    core.execute(Command::SendByCable { ids: ids(books) }, |event| {
        if let Event::DeviceConflict { id, .. } = event {
            asked += 1;
            let (choice, apply_to_all) = answer;
            core.execute(
                Command::ResolveConflict {
                    id,
                    choice,
                    apply_to_all,
                },
                |_| {},
            );
        }
        events.push(event);
    });
    (events, asked)
}

fn on_kindle(sandbox: &Sandbox) -> Vec<String> {
    Sandbox::files_in(&kindle(sandbox).join("documents"))
}

fn failures(events: &[Event]) -> Vec<Error> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::SendFailed { error, .. } => Some(error.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_kindle_is_noticed_when_plugged_and_unplugged() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let connected = |core: &Core| run(core, Command::DetectKindle)[0].clone();

    assert_eq!(connected(&core), Event::Kindle { connected: false });
    // Uma unidade qualquer com uma pasta "documents" não é um Kindle.
    fs::create_dir_all(kindle(&sandbox).join("documents")).unwrap();
    assert_eq!(connected(&core), Event::Kindle { connected: false });
    plug(&sandbox);
    assert_eq!(connected(&core), Event::Kindle { connected: true });
    fs::remove_dir_all(kindle(&sandbox)).unwrap();
    assert_eq!(connected(&core), Event::Kindle { connected: false });
}

#[test]
fn a_sent_book_is_copied_with_its_cover_and_stays_in_the_folder() {
    for format in [Format::Mobi, Format::Azw3] {
        let sandbox = Sandbox::new();
        let core = core(&sandbox);
        plug(&sandbox);
        let books = convert(&core, &sandbox, &["Um"], format);
        let (id, book) = books[0].clone();

        let events = send(&core, &books);

        assert!(
            events.contains(&Event::Sent { id, cover: true }),
            "{events:?}"
        );
        assert_eq!(
            events.last(),
            Some(&Event::SendFinished {
                sent: 1,
                connected: true
            })
        );
        let name = book.file_name().unwrap();
        let copy = kindle(&sandbox).join("documents").join(name);
        assert_eq!(fs::read(copy).unwrap(), fs::read(&book).unwrap());
        assert_eq!(on_kindle(&sandbox).len(), 1);
        let thumbnails = kindle(&sandbox).join("system/thumbnails");
        let [thumbnail] = &Sandbox::files_in(&thumbnails)[..] else {
            panic!("esperava uma miniatura");
        };
        assert!(thumbnail.starts_with("thumbnail_"), "{thumbnail}");
        assert!(thumbnail.ends_with("_PDOC_portrait.jpg"), "{thumbnail}");
        image::load_from_memory(&fs::read(thumbnails.join(thumbnail)).unwrap()).unwrap();
    }
}

#[test]
fn an_epub_is_not_sent() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Epub);

    let events = send(&core, &books);

    assert_eq!(
        events,
        [Event::SendFinished {
            sent: 0,
            connected: true
        }]
    );
    assert!(on_kindle(&sandbox).is_empty());
}

#[test]
fn without_a_kindle_nothing_is_sent() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);

    assert_eq!(
        send(&core, &books),
        [Event::Rejected {
            error: Error::NoKindle
        }]
    );
}

#[test]
fn a_book_already_on_the_kindle_is_replaced_skipped_or_kept_beside() {
    for (choice, expected, copied) in [
        (Choice::Replace, vec!["Um.mobi"], true),
        (Choice::Skip, vec!["Um.mobi"], false),
        (Choice::KeepBoth, vec!["Um (2).mobi", "Um.mobi"], false),
    ] {
        let sandbox = Sandbox::new();
        let core = core(&sandbox);
        plug(&sandbox);
        let books = convert(&core, &sandbox, &["Um"], Format::Mobi);
        let there = kindle(&sandbox).join("documents/Um.mobi");
        fs::write(&there, b"o antigo").unwrap();

        let (events, asked) = send_answering(&core, &books, (choice, false));

        assert_eq!(asked, 1);
        assert_eq!(on_kindle(&sandbox), expected);
        let replaced = fs::read(&there).unwrap() != b"o antigo";
        assert_eq!(replaced, copied, "{choice:?}");
        let skipped = events.contains(&Event::SendSkipped { id: books[0].0 });
        assert_eq!(skipped, choice == Choice::Skip);
    }
}

#[test]
fn one_answer_can_serve_every_conflict() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um", "Dois"], Format::Mobi);
    send(&core, &books);

    let (events, asked) = send_answering(&core, &books, (Choice::Skip, true));

    assert_eq!(asked, 1);
    assert_eq!(
        events.last(),
        Some(&Event::SendFinished {
            sent: 0,
            connected: true
        })
    );
}

#[test]
fn a_book_that_does_not_fit_leaves_nothing_on_the_kindle() {
    let sandbox = Sandbox::new();
    let core = core_with_space(&sandbox, 10);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);

    let events = send(&core, &books);

    assert_eq!(failures(&events), [Error::DeviceFull]);
    assert!(on_kindle(&sandbox).is_empty());
}

#[test]
fn a_book_missing_from_the_folder_says_so_and_the_others_go() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um", "Dois"], Format::Mobi);
    fs::remove_file(&books[0].1).unwrap();

    let events = send(&core, &books);

    assert_eq!(failures(&events), [Error::BookNotFound]);
    assert_eq!(on_kindle(&sandbox).len(), 1);
}

/// Só no Unix dá para tirar uma pasta com um arquivo aberto, como o cabo tira.
#[cfg(unix)]
#[test]
fn unplugging_in_the_middle_of_a_copy_is_reported() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um", "Dois"], Format::Mobi);
    let mut events = Vec::new();

    core.execute(Command::SendByCable { ids: ids(&books) }, |event| {
        if matches!(event, Event::Sending { done: 1.., .. }) {
            let _ = fs::remove_dir_all(kindle(&sandbox));
        }
        events.push(event);
    });

    assert_eq!(
        failures(&events),
        [Error::DeviceDisconnected, Error::DeviceDisconnected]
    );
    assert_eq!(
        events.last(),
        Some(&Event::SendFinished {
            sent: 0,
            connected: false
        })
    );
}

#[test]
fn what_an_interrupted_copy_left_is_removed_on_the_next_send() {
    let sandbox = Sandbox::new();
    let core = core(&sandbox);
    plug(&sandbox);
    let books = convert(&core, &sandbox, &["Um"], Format::Mobi);
    let leftover = kindle(&sandbox).join("documents/.tanko-1-0.tmp");
    fs::write(&leftover, b"metade").unwrap();

    send(&core, &books);

    assert_eq!(on_kindle(&sandbox), ["Um.mobi"]);
}

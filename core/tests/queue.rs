mod support;

use std::path::{Path, PathBuf};

use support::info;
use support::{Sandbox, add, convert_queue, jpeg, run};
use tanko_core::{BookId, Command, Core, Error, Event, Format};

fn book(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(10))])
}

fn broken(sandbox: &Sandbox, name: &str) -> PathBuf {
    let path = sandbox.dir.path().join(name);
    std::fs::write(&path, b"isto nao e um zip").unwrap();
    path
}

fn added(events: &[Event]) -> Vec<(BookId, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Added { id, info, .. } => Some((*id, info.name.clone())),
            _ => None,
        })
        .collect()
}

fn ids(core: &Core, sources: &[&Path]) -> Vec<BookId> {
    added(&add(core, sources))
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

fn started(events: &[Event]) -> Vec<BookId> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Started { id } => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn each_source_becomes_a_book_in_natural_order() {
    let sandbox = Sandbox::new();
    let ten = book(&sandbox, "v10.cbz");
    let two = book(&sandbox, "v2.cbz");
    let core = sandbox.core();

    let events = add(&core, &[&ten, &two]);

    assert_eq!(added(&events), [(1, "v2".into()), (2, "v10".into())]);
}

#[test]
fn a_source_already_waiting_does_not_enter_twice() {
    let sandbox = Sandbox::new();
    let source = book(&sandbox, "a.cbz");
    let core = sandbox.core();

    assert_eq!(ids(&core, &[&source, &source]), [1, 1]);
    assert_eq!(ids(&core, &[&source]), [1]);
    assert_eq!(started(&convert_queue(&core)), [1]);
    // Depois de pronto, soltar de novo é pedir outro Livro.
    assert_eq!(ids(&core, &[&source]), [2]);
}

#[test]
fn a_failure_in_the_middle_stays_on_its_book_and_the_others_are_made() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let middle = broken(&sandbox, "b.cbz");
    let last = book(&sandbox, "c.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &middle, &last]);

    let events = convert_queue(&core);

    let results: Vec<(BookId, bool)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Completed { id, .. } => Some((*id, true)),
            Event::Failed { id, error } => {
                assert!(matches!(error, Error::UnreadableSource { .. }));
                Some((*id, false))
            }
            _ => None,
        })
        .collect();
    assert_eq!(results, [(1, true), (2, false), (3, true)]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "c.mobi"]);
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn converting_again_retries_only_what_is_not_done() {
    let sandbox = Sandbox::new();
    let good = book(&sandbox, "a.cbz");
    let bad = broken(&sandbox, "b.cbz");
    let core = sandbox.core();
    add(&core, &[&good, &bad]);
    convert_queue(&core);

    book(&sandbox, "b.cbz");
    let events = convert_queue(&core);

    assert_eq!(started(&events), [2]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "b.mobi"]);
}

#[test]
fn a_removed_book_is_not_converted() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let second = book(&sandbox, "b.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &second]);

    let events = run(&core, Command::Remove { id: 1 });
    convert_queue(&core);

    assert_eq!(events, [Event::Removed { id: 1 }]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["b.mobi"]);
    assert!(first.exists());
}

#[test]
fn the_queue_can_change_while_it_is_being_converted() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let second = book(&sandbox, "b.cbz");
    let late = book(&sandbox, "c.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &second]);

    let mut during = Vec::new();
    let mut events = Vec::new();
    let all = Command::ConvertQueue {
        format: Format::default(),
    };
    core.execute(all, |event| {
        if event == (Event::Started { id: 1 }) {
            // O que está sendo convertido não sai; o que espera, sim.
            during.extend(run(&core, Command::Remove { id: 1 }));
            during.extend(run(&core, Command::Remove { id: 2 }));
            during.extend(add(&core, &[&late]));
            during.extend(convert_queue(&core));
        }
        events.push(event);
    });

    assert_eq!(
        during,
        [
            Event::Removed { id: 2 },
            Event::Added {
                id: 3,
                source: late.clone(),
                info: info("c")
            },
        ]
    );
    assert_eq!(started(&events), [1]);
    assert_eq!(started(&convert_queue(&core)), [3]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "c.mobi"]);
}

#[test]
fn only_the_chosen_books_are_converted_and_the_others_keep_waiting() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let middle = book(&sandbox, "b.cbz");
    let last = book(&sandbox, "c.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &middle, &last]);

    // A ordem é a da Fila, não a do pedido.
    let events = run(
        &core,
        Command::ConvertSelected {
            ids: vec![3, 1],
            format: Format::default(),
        },
    );

    assert_eq!(started(&events), [1, 3]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "c.mobi"]);
    assert_eq!(started(&convert_queue(&core)), [2]);
}

fn names(events: &[Event]) -> Vec<String> {
    added(events).into_iter().map(|(_, name)| name).collect()
}

#[test]
fn a_folder_of_archives_becomes_one_book_per_archive_in_natural_order() {
    let sandbox = Sandbox::new();
    std::fs::create_dir(sandbox.dir.path().join("Obra")).unwrap();
    book(&sandbox, "Obra/Obra 10.cbz");
    book(&sandbox, "Obra/Obra 2.zip");
    book(&sandbox, "Obra/Obra 1.CBZ");
    // O que acompanha os arquivos sem ser Livro de ninguém.
    sandbox.file("Obra/cover.jpg", &jpeg(20));
    sandbox.file("Obra/details.json", b"{}");
    sandbox.file("Obra/.oculto.cbz", b"lixo");
    let core = sandbox.core();

    let events = add(&core, &[&sandbox.dir.path().join("Obra")]);

    assert_eq!(names(&events), ["Obra 1", "Obra 2", "Obra 10"]);
    convert_queue(&core);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["Obra 1.mobi", "Obra 10.mobi", "Obra 2.mobi"]
    );
}

#[test]
fn inside_a_folder_of_archives_each_image_folder_and_the_loose_images_are_books() {
    let sandbox = Sandbox::new();
    sandbox.file("Obra/Extra/1.jpg", &jpeg(1));
    sandbox.file("Obra/01.jpg", &jpeg(2));
    sandbox.file("Obra/02.jpg", &jpeg(3));
    sandbox.file("Obra/Vazia/notas.txt", b"");
    std::fs::create_dir(sandbox.dir.path().join("Obra/Volume 1")).unwrap();
    book(&sandbox, "Obra/Volume 1/Cap 1.cbz");

    let events = add(&sandbox.core(), &[&sandbox.dir.path().join("Obra")]);

    // As imagens soltas levam o nome da pasta onde estão.
    assert_eq!(names(&events), ["Obra", "Extra", "Cap 1"]);
}

#[test]
fn a_folder_without_archives_is_still_a_single_book() {
    let sandbox = Sandbox::new();
    sandbox.file("Obra/Cap 1/1.jpg", &jpeg(1));
    sandbox.file("Obra/Cap 2/1.jpg", &jpeg(2));
    sandbox.file("Obra/cover.jpg", &jpeg(3));

    let events = add(&sandbox.core(), &[&sandbox.dir.path().join("Obra")]);

    assert_eq!(names(&events), ["Obra"]);
}

//! Fontes com imagens que não podem ser lidas.

mod support;

use std::path::PathBuf;

use image::ImageFormat;
use support::{Sandbox, add, convert_queue, image, jpeg, read_mobi, run, without_density};
use tanko_core::{BookId, Command, Error, Event, Format};

fn anyway(id: BookId) -> Command {
    Command::ConvertAnyway {
        id,
        format: Format::default(),
    }
}

/// Um JPEG que acaba no meio, como em um download interrompido.
fn cut() -> Vec<u8> {
    let data = jpeg(2);
    data[..data.len() - 20].to_vec()
}

/// Um PNG que acaba no meio.
fn bad_png() -> Vec<u8> {
    let data = image(3, 60, 80, ImageFormat::Png);
    data[..data.len() / 2].to_vec()
}

/// Três Páginas boas, intercaladas com duas imagens com defeito.
fn damaged(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(
        name,
        &[
            ("1.jpg", cut()),
            ("2.jpg", jpeg(20)),
            ("3.png", bad_png()),
            ("4.jpg", jpeg(40)),
            ("5.jpg", jpeg(50)),
        ],
    )
}

fn names() -> Vec<String> {
    vec!["1.jpg".into(), "3.png".into()]
}

fn outcomes(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|e| matches!(e, Event::Completed { .. } | Event::Failed { .. }))
        .collect()
}

#[test]
fn a_corrupt_image_stops_the_book_and_every_one_is_listed() {
    let sandbox = Sandbox::original();
    let source = damaged(&sandbox, "a.cbz");

    let events = sandbox.convert(&source);

    assert_eq!(
        outcomes(&events),
        [&Event::Failed {
            id: 1,
            error: Error::CorruptImages { names: names() }
        }]
    );
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn the_other_books_in_the_queue_are_still_made() {
    let sandbox = Sandbox::original();
    let first = damaged(&sandbox, "a.cbz");
    let second = sandbox.cbz("b.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&first, &second]);

    convert_queue(&core);

    assert_eq!(Sandbox::files_in(&sandbox.books()), ["b.mobi"]);
}

#[test]
fn converting_anyway_leaves_the_corrupt_images_out_and_says_so() {
    let sandbox = Sandbox::original();
    let source = damaged(&sandbox, "a.cbz");
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);

    let events = run(&core, anyway(1));

    let path = sandbox.books().join("a.mobi");
    assert_eq!(events.first(), Some(&Event::Waiting { id: 1 }));
    assert_eq!(
        outcomes(&events),
        [&Event::Completed {
            id: 1,
            book: path.clone(),
            book_parts: Vec::new(),
            missing: names(),
            send_to_kindle: None
        }]
    );
    let pages = [20, 40, 50].map(|shade| without_density(&jpeg(shade)));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.pages, pages);
    // A primeira imagem falhou: a Capa é a primeira que sobrou.
    assert_eq!(mobi.cover, pages[0]);
}

#[test]
fn converting_anyway_during_a_conversion_waits_for_its_turn() {
    let sandbox = Sandbox::original();
    let first = damaged(&sandbox, "a.cbz");
    let second = sandbox.cbz("b.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&first, &second]);

    let mut during = Vec::new();
    let mut events = Vec::new();
    let convert = Command::ConvertQueue {
        format: Format::default(),
    };
    core.execute(convert, |event| {
        if event == (Event::Started { id: 2 }) {
            during.extend(run(&core, anyway(1)));
        }
        events.push(event);
    });

    assert_eq!(during, [Event::Waiting { id: 1 }]);
    let done: Vec<BookId> = events
        .iter()
        .filter_map(|e| match e {
            Event::Completed { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(done, [2, 1]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "b.mobi"]);
}

#[test]
fn converting_anyway_does_nothing_for_a_book_that_is_not_waiting() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz("a.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);

    assert_eq!(run(&core, anyway(1)), []);
    assert_eq!(run(&core, anyway(9)), []);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi"]);
}

#[test]
fn a_source_with_no_readable_image_makes_no_book_even_if_asked() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz("a.cbz", &[("1.jpg", cut())]);
    let core = sandbox.core();
    add(&core, &[&source]);
    let error = Error::NoReadableImages {
        names: vec!["1.jpg".into()],
    };
    let failed = Event::Failed { id: 1, error };

    assert_eq!(outcomes(&convert_queue(&core)), [&failed]);
    assert_eq!(outcomes(&run(&core, anyway(1))), [&failed]);
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
}

#[test]
fn a_jpeg_is_only_whole_if_it_reaches_its_own_end() {
    let sandbox = Sandbox::original();
    // Um segmento de metadados com um marcador de fim, como o de uma miniatura.
    let with_thumbnail = |data: Vec<u8>| {
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1, 0x00, 0x06, 0xff, 0xd8, 0xff, 0xd9];
        out.extend_from_slice(&data[2..]);
        out
    };
    let mut trailing = jpeg(10);
    trailing.extend_from_slice(b"sobra depois do fim");
    let whole = sandbox.cbz(
        "inteiras.cbz",
        &[("1.jpg", with_thumbnail(jpeg(10))), ("2.jpg", trailing)],
    );
    let broken = sandbox.cbz(
        "cortada.cbz",
        &[("1.jpg", jpeg(10)), ("2.jpg", with_thumbnail(cut()))],
    );

    assert!(matches!(
        sandbox.convert(&whole).last(),
        Some(Event::Completed { missing, .. }) if missing.is_empty()
    ));
    assert!(matches!(
        sandbox.convert(&broken).last(),
        Some(Event::Failed {
            error: Error::CorruptImages { .. },
            ..
        })
    ));
}

#[test]
fn a_corrupt_loose_image_in_a_folder_is_listed_too() {
    let sandbox = Sandbox::original();
    let folder = sandbox.dir.path().join("pasta");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("1.jpg"), cut()).unwrap();
    std::fs::write(folder.join("2.jpg"), jpeg(20)).unwrap();

    let events = sandbox.convert(&folder);

    let error = Error::CorruptImages {
        names: vec!["1.jpg".into()],
    };
    assert_eq!(outcomes(&events), [&Event::Failed { id: 1, error }]);
}

#[test]
fn a_chapter_that_starts_with_a_corrupt_image_still_enters_the_index() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz(
        "a.cbz",
        &[
            ("um/1.jpg", jpeg(10)),
            ("dois/1.jpg", cut()),
            ("dois/2.jpg", jpeg(30)),
            ("tres/1.jpg", cut()),
        ],
    );
    let core = sandbox.core();
    add(&core, &[&source]);

    let events = run(
        &core,
        Command::ConvertAnyway {
            id: 1,
            format: Format::Epub,
        },
    );

    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    let epub = support::read_epub(&sandbox.books().join("a.epub"));
    // "dois" vem antes de "um" na ordem natural; "tres" ficou sem Páginas.
    assert_eq!(epub.chapters, [("dois".into(), 0), ("um".into(), 1)]);
}

mod support;

use std::{
    io::Cursor,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use image::{ImageFormat, Rgb, RgbImage};
use support::{Sandbox, add, image, read_epub, run};
use tanko_core::{
    BookId, Command, Core, DoublePages, Error, Event, Format, ImageRef, ReadingDirection,
};

/// Uma imagem com um degradê dentro de uma margem branca, para o corte e o
/// contraste terem o que fazer.
fn drawing(width: u32, height: u32, dark: u8) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        let margin = x < width / 10 || x >= width - width / 10 || y < height / 10;
        let tone = dark + ((x * 120 / width) as u8);
        Rgb([if margin { 255 } else { tone }; 3])
    });
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

/// Uma Página simples, uma dupla e outra simples, em dois Capítulos.
fn source(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(
        name,
        &[
            ("um/1.png", drawing(300, 400, 30)),
            ("um/2.png", drawing(600, 400, 60)),
            ("dois/3.png", drawing(300, 400, 90)),
        ],
    )
}

fn added(events: Vec<Event>) -> BookId {
    match events.first() {
        Some(Event::Added { id, .. }) => *id,
        other => panic!("esperava a Fonte na Fila, veio {other:?}"),
    }
}

fn images(core: &Core, id: BookId) -> Vec<ImageRef> {
    match run(core, Command::ListImages { id }).pop() {
        Some(Event::Images { images, .. }) => images,
        other => panic!("esperava as imagens, veio {other:?}"),
    }
}

fn ask(core: &Core, id: BookId, image: &str, session: u64) -> Vec<Event> {
    run(
        core,
        Command::PreviewImage {
            id,
            image: image.into(),
            session,
        },
    )
}

/// O que está na Fonte e as Páginas do preview de uma imagem.
fn shown(core: &Core, id: BookId, image: &str) -> (Vec<u8>, Vec<Vec<u8>>) {
    match ask(core, id, image, 1).pop() {
        Some(Event::Preview {
            original, pages, ..
        }) => (
            BASE64.decode(original).unwrap(),
            pages.iter().map(|p| BASE64.decode(p).unwrap()).collect(),
        ),
        other => panic!("esperava o preview, veio {other:?}"),
    }
}

fn previewed(core: &Core, id: BookId) -> Vec<Vec<u8>> {
    images(core, id)
        .iter()
        .flat_map(|image| shown(core, id, &image.key).1)
        .collect()
}

fn converted(core: &Core) -> Vec<Vec<u8>> {
    let convert = Command::ConvertQueue {
        format: Format::Epub,
    };
    match run(core, convert).pop() {
        Some(Event::Completed { book, .. }) => read_epub(&book).pages,
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

/// O preview de um Livro e, em seguida, o que a conversão grava.
fn both(sandbox: &Sandbox, sources: &[&Path]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let core = sandbox.core();
    let id = added(add(&core, sources));
    let preview = previewed(&core, id);
    (preview, converted(&core))
}

fn assert_same(sandbox: &Sandbox, sources: &[&Path], pages: usize) {
    let (preview, book) = both(sandbox, sources);
    assert_eq!(preview.len(), pages);
    assert!(preview == book, "o preview difere do Livro gravado");
}

#[test]
fn the_preview_is_what_the_conversion_writes() {
    for direction in [ReadingDirection::RightToLeft, ReadingDirection::LeftToRight] {
        for (double_pages, pages) in [
            (DoublePages::Split, 4),
            (DoublePages::Rotate, 3),
            (DoublePages::SplitAndRotate, 5),
        ] {
            let sandbox = Sandbox::new();
            sandbox.execute(Command::SetReadingDirection { direction });
            sandbox.execute(Command::SetDoublePages { double_pages });
            assert_same(&sandbox, &[&source(&sandbox, "a.cbz")], pages);
        }
    }
}

#[test]
fn the_original_profile_shows_the_images_as_they_are() {
    let sandbox = Sandbox::original();
    assert_same(&sandbox, &[&source(&sandbox, "a.cbz")], 3);
}

#[test]
fn a_landscape_book_is_previewed_rotated() {
    let sandbox = Sandbox::new();
    let book = sandbox.cbz(
        "p.cbz",
        &[
            ("1.png", drawing(600, 400, 30)),
            ("2.png", drawing(600, 400, 60)),
        ],
    );
    assert_same(&sandbox, &[&book], 2);
}

#[test]
fn a_joined_book_is_previewed_in_its_reading_order() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let first = source(&sandbox, "a.cbz");
    let second = sandbox.cbz("b.cbz", &[("1.png", drawing(300, 400, 120))]);
    let events = add(&core, &[&first, &second]);
    let ids: Vec<BookId> = events
        .iter()
        .filter_map(|event| match event {
            Event::Added { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let id = match run(&core, Command::Join { ids }).first() {
        Some(Event::Joined { id, .. }) => *id,
        other => panic!("esperava a Junção, veio {other:?}"),
    };
    assert_eq!(images(&core, id).len(), 4);
    let preview = previewed(&core, id);
    assert!(preview == converted(&core));
}

#[test]
fn the_image_shown_is_the_one_in_the_source_and_nothing_is_written() {
    let sandbox = Sandbox::new();
    let original = drawing(300, 400, 30);
    let book = sandbox.cbz("a.cbz", &[("1.png", original.clone())]);
    let before = std::fs::read(&book).unwrap();
    let core = sandbox.core();
    let id = added(add(&core, &[&book]));
    let image = images(&core, id).remove(0);
    assert_eq!(shown(&core, id, &image.key).0, original);
    assert_eq!(std::fs::read(&book).unwrap(), before);
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn a_change_of_settings_shows_in_the_open_preview() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&source(&sandbox, "a.cbz")]));
    let spread = images(&core, id)
        .into_iter()
        .find(|i| i.name.ends_with("2.png"))
        .unwrap();
    let manga = shown(&core, id, &spread.key).1;
    run(
        &core,
        Command::SetReadingDirection {
            direction: ReadingDirection::LeftToRight,
        },
    );
    let comic = shown(&core, id, &spread.key).1;
    assert_eq!(comic, [manga[1].clone(), manga[0].clone()]);
}

fn measure(core: &Core, id: BookId, session: u64) -> Vec<Event> {
    run(core, Command::MeasurePreview { id, session })
}

/// Um Livro grande, em que só as imagens fora da amostra têm tons escuros: o
/// contraste medido no Livro inteiro é outro.
fn long_book(sandbox: &Sandbox) -> PathBuf {
    let entries: Vec<(String, Vec<u8>)> = (0..40)
        .map(|i| {
            let dark = if i == 0 { 0 } else { 80 };
            (format!("{i:02}.png"), drawing(120, 160, dark))
        })
        .collect();
    let entries: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    sandbox.cbz("g.cbz", &entries)
}

fn exact(events: &[Event]) -> bool {
    match events {
        [Event::Preview { exact, .. }] => *exact,
        other => panic!("esperava o preview, veio {other:?}"),
    }
}

#[test]
fn the_first_pages_do_not_wait_for_the_whole_book() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&long_book(&sandbox)]));
    let keys: Vec<String> = images(&core, id).into_iter().map(|i| i.key).collect();
    assert!(!exact(&ask(&core, id, &keys[1], 1)));

    let at = |done| Event::Measuring {
        id,
        done,
        total: 40,
    };
    assert_eq!(
        measure(&core, id, 1),
        [at(15), at(30), at(40), Event::Measured { id }]
    );
    assert!(exact(&ask(&core, id, &keys[1], 1)));
    assert_eq!(measure(&core, id, 1), [Event::Measured { id }]);
    let preview = previewed(&core, id);
    assert!(preview == converted(&core), "o preview difere do Livro");
}

#[test]
fn a_small_book_is_exact_from_the_start() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&source(&sandbox, "a.cbz")]));
    let key = images(&core, id).remove(0).key;
    assert!(exact(&ask(&core, id, &key, 1)));
}

#[test]
fn a_closed_preview_answers_nothing_and_stops_measuring() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&long_book(&sandbox)]));
    let key = images(&core, id).remove(0).key;
    run(&core, Command::ClosePreview { session: 1 });
    assert!(ask(&core, id, &key, 1).is_empty());
    assert!(measure(&core, id, 1).is_empty());

    // Fechado no meio da medição, ela para no lote em que está.
    let mut events = Vec::new();
    core.execute(Command::MeasurePreview { id, session: 2 }, |event| {
        core.execute(Command::ClosePreview { session: 2 }, |_| {});
        events.push(event);
    });
    assert_eq!(
        events,
        [Event::Measuring {
            id,
            done: 15,
            total: 40
        }]
    );
}

#[test]
fn a_bad_image_does_not_stop_the_others() {
    let sandbox = Sandbox::new();
    let book = sandbox.cbz(
        "a.cbz",
        &[
            ("1.png", image(100, 60, 80, ImageFormat::Png)),
            ("2.png", b"estragada".to_vec()),
        ],
    );
    let core = sandbox.core();
    let id = added(add(&core, &[&book]));
    let keys: Vec<String> = images(&core, id).into_iter().map(|i| i.key).collect();
    assert_eq!(
        ask(&core, id, &keys[1], 1).pop(),
        Some(Event::ImagePreviewFailed {
            id,
            image: keys[1].clone(),
            error: Error::CorruptImages {
                names: vec!["2.png".into()]
            },
        })
    );
    assert_eq!(shown(&core, id, &keys[0]).1.len(), 1);
    assert!(matches!(
        ask(&core, id, "nenhuma.png", 1).pop(),
        Some(Event::ImagePreviewFailed {
            error: Error::SourceNotFound,
            ..
        })
    ));
}

fn keep_whole(core: &Core, id: BookId, image: &str, keep_whole: bool) -> Vec<Event> {
    run(
        core,
        Command::SetKeepWhole {
            id,
            image: image.into(),
            keep_whole,
        },
    )
}

/// Se a opção vale para a imagem e, valendo, se está marcada.
fn mark(core: &Core, id: BookId, image: &str) -> Option<bool> {
    match ask(core, id, image, 1).pop() {
        Some(Event::Preview { keep_whole, .. }) => keep_whole,
        other => panic!("esperava o preview, veio {other:?}"),
    }
}

/// A chave da imagem cujo nome termina assim.
fn key(core: &Core, id: BookId, name: &str) -> String {
    let found = images(core, id)
        .into_iter()
        .find(|i| i.name.ends_with(name));
    found.expect("a imagem está na Fonte").key
}

#[test]
fn a_marked_double_page_comes_out_whole_in_both_reading_directions() {
    for direction in [ReadingDirection::RightToLeft, ReadingDirection::LeftToRight] {
        for double_pages in [DoublePages::Split, DoublePages::SplitAndRotate] {
            let sandbox = Sandbox::new();
            sandbox.execute(Command::SetReadingDirection { direction });
            // Como a imagem sai quando todas as Páginas duplas são giradas.
            sandbox.execute(Command::SetDoublePages {
                double_pages: DoublePages::Rotate,
            });
            let core = sandbox.core();
            let id = added(add(&core, &[&source(&sandbox, "a.cbz")]));
            let spread = key(&core, id, "2.png");
            let rotated = shown(&core, id, &spread).1;
            sandbox.execute(Command::SetDoublePages { double_pages });
            let before = previewed(&core, id);

            assert_eq!(mark(&core, id, &spread), Some(false));
            assert!(matches!(
                keep_whole(&core, id, &spread, true).as_slice(),
                [Event::Edited { .. }]
            ));
            assert_eq!(mark(&core, id, &spread), Some(true));
            assert_eq!(shown(&core, id, &spread).1, rotated);
            // O resto do Livro não muda: as duas imagens antes da marcada.
            let after = previewed(&core, id);
            assert_eq!(after.len(), 3);
            assert_eq!(after[..2], before[..2]);
            assert!(after == converted(&core));
        }
    }
}

#[test]
fn a_mark_can_be_undone_and_is_kept_after_reopening() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&source(&sandbox, "a.cbz")]));
    let spread = key(&core, id, "2.png");
    let split = shown(&core, id, &spread).1;

    keep_whole(&core, id, &spread, true);
    drop(core);
    let core = sandbox.core();
    assert_eq!(mark(&core, id, &spread), Some(true));
    assert_eq!(shown(&core, id, &spread).1.len(), 1);

    keep_whole(&core, id, &spread, false);
    assert_eq!(mark(&core, id, &spread), Some(false));
    assert_eq!(shown(&core, id, &spread).1, split);
}

#[test]
fn the_option_is_offered_only_for_what_is_treated_as_a_double_page() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let id = added(add(&core, &[&source(&sandbox, "a.cbz")]));
    let (single, spread) = (key(&core, id, "1.png"), key(&core, id, "2.png"));
    assert_eq!(mark(&core, id, &single), None);
    // Girando todas, ela já sai inteira.
    sandbox.execute(Command::SetDoublePages {
        double_pages: DoublePages::Rotate,
    });
    assert_eq!(mark(&core, id, &spread), None);

    let landscape = Sandbox::new();
    let core = landscape.core();
    let book = landscape.cbz("p.cbz", &[("1.png", drawing(600, 400, 30))]);
    let id = added(add(&core, &[&book]));
    assert_eq!(mark(&core, id, &key(&core, id, "1.png")), None);

    let original = Sandbox::original();
    let core = original.core();
    let id = added(add(&core, &[&source(&original, "a.cbz")]));
    assert_eq!(mark(&core, id, &key(&core, id, "2.png")), None);
}

#[test]
fn marks_follow_their_images_into_a_joining_and_out_of_it() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let first = source(&sandbox, "a.cbz");
    let second = source(&sandbox, "b.cbz");
    let ids: Vec<BookId> = add(&core, &[&first, &second])
        .iter()
        .filter_map(|event| match event {
            Event::Added { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let (a, b) = (ids[0], ids[1]);
    keep_whole(&core, a, &key(&core, a, "2.png"), true);
    let joined = match run(&core, Command::Join { ids }).first() {
        Some(Event::Joined { id, .. }) => *id,
        other => panic!("esperava a Junção, veio {other:?}"),
    };
    let spreads: Vec<String> = images(&core, joined)
        .into_iter()
        .filter(|i| i.name.ends_with("2.png"))
        .map(|i| i.key)
        .collect();
    assert_eq!(mark(&core, joined, &spreads[0]), Some(true));
    assert_eq!(mark(&core, joined, &spreads[1]), Some(false));
    keep_whole(&core, joined, &spreads[1], true);

    run(&core, Command::Unjoin { id: joined });
    for id in [a, b] {
        assert_eq!(mark(&core, id, &key(&core, id, "2.png")), Some(true));
    }
}

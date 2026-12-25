mod support;

use std::io::Cursor;

use image::{ImageFormat, Rgb, RgbImage};
use support::{Sandbox, image, read_azw3, read_epub, read_mobi, without_density};
use tanko_core::{Adjustments, Command, DoublePages, Event, Format, ReadingDirection, Settings};

const LEFT: u8 = 40;
const RIGHT: u8 = 200;
const SINGLE: u8 = 120;
const NO_ADJUSTMENTS: Adjustments = Adjustments {
    crop_margins: false,
    crop_page_numbers: false,
    contrast: false,
};

/// O Paperwhite 2018 sem corte nem contraste, para os tons chegarem como foram
/// desenhados.
fn paperwhite() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.select("paperwhite-2018");
    sandbox.execute(Command::SetAdjustments {
        adjustments: NO_ADJUSTMENTS,
    });
    sandbox
}

/// Uma Página dupla com um tom em cada metade.
fn spread() -> Vec<u8> {
    let image = RgbImage::from_fn(120, 80, |x, _| Rgb([if x < 60 { LEFT } else { RIGHT }; 3]));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

fn sandbox(direction: ReadingDirection, double_pages: DoublePages) -> Sandbox {
    let sandbox = paperwhite();
    sandbox.execute(Command::SetReadingDirection { direction });
    sandbox.execute(Command::SetDoublePages { double_pages });
    sandbox
}

/// Converte uma Fonte com uma Página simples, uma dupla e outra simples.
fn convert(sandbox: &Sandbox, format: Format) -> support::Book {
    let single = image(SINGLE, 60, 80, ImageFormat::Png);
    let source = sandbox.cbz(
        "d.cbz",
        &[
            ("1.png", single.clone()),
            ("2.png", spread()),
            ("3.png", single),
        ],
    );
    let book = match sandbox.convert_to(&source, format).pop() {
        Some(Event::Completed { book, .. }) => book,
        other => panic!("esperava um Livro, veio {other:?}"),
    };
    match format {
        Format::Mobi => read_mobi(&book),
        Format::Azw3 => read_azw3(&book),
        Format::Epub => read_epub(&book),
    }
}

/// O que se vê em cada Página: o tom no alto e o tom embaixo. Uma Página
/// inteira de um tom só repete o mesmo; a Página dupla girada mostra os dois.
fn seen(pages: &[Vec<u8>]) -> Vec<(u8, u8)> {
    let tone = |value: u8| {
        [LEFT, SINGLE, RIGHT]
            .into_iter()
            .find(|t| t.abs_diff(value) <= 8)
            .unwrap_or_else(|| panic!("tom inesperado: {value}"))
    };
    pages
        .iter()
        .map(|page| {
            let page = image::load_from_memory(page).unwrap().into_luma8();
            assert_eq!(page.dimensions(), (1072, 1448));
            let at = |y| tone(page.get_pixel(536, y)[0]);
            (at(300), at(1148))
        })
        .collect()
}

const fn whole(tone: u8) -> (u8, u8) {
    (tone, tone)
}

/// Girada 90° no sentido anti-horário: o lado direito vai para o alto.
const ROTATED: (u8, u8) = (RIGHT, LEFT);

#[test]
fn the_right_half_comes_first_from_right_to_left_by_default() {
    let sandbox = paperwhite();

    let book = convert(&sandbox, Format::Mobi);

    assert_eq!(seen(&book.pages), [SINGLE, RIGHT, LEFT, SINGLE].map(whole));
}

#[test]
fn each_treatment_follows_the_reading_direction() {
    use DoublePages::{Rotate, Split, SplitAndRotate};
    use ReadingDirection::{LeftToRight, RightToLeft};
    let single = whole(SINGLE);
    let (left, right) = (whole(LEFT), whole(RIGHT));

    for (direction, double_pages, spread) in [
        (RightToLeft, Split, vec![right, left]),
        (LeftToRight, Split, vec![left, right]),
        (RightToLeft, Rotate, vec![ROTATED]),
        (LeftToRight, Rotate, vec![ROTATED]),
        (RightToLeft, SplitAndRotate, vec![right, left, ROTATED]),
        (LeftToRight, SplitAndRotate, vec![left, right, ROTATED]),
    ] {
        let book = convert(&sandbox(direction, double_pages), Format::Mobi);

        let expected: Vec<_> = [vec![single], spread, vec![single]].concat();
        assert_eq!(
            seen(&book.pages),
            expected,
            "{direction:?}, {double_pages:?}"
        );
    }
}

#[test]
fn a_landscape_book_keeps_each_image_whole_and_turns_it() {
    for double_pages in [DoublePages::Split, DoublePages::SplitAndRotate] {
        let sandbox = sandbox(ReadingDirection::RightToLeft, double_pages);
        // A maioria em paisagem basta: a folha de rosto em retrato não muda.
        let source = sandbox.cbz(
            "p.cbz",
            &[
                ("1.png", spread()),
                ("2.png", image(SINGLE, 60, 80, ImageFormat::Png)),
                ("3.png", spread()),
            ],
        );

        let book = match sandbox.convert(&source).pop() {
            Some(Event::Completed { book, .. }) => read_mobi(&book),
            other => panic!("esperava um Livro, veio {other:?}"),
        };

        assert_eq!(seen(&book.pages), [ROTATED, whole(SINGLE), ROTATED]);
        // A Capa é a imagem inteira, com os dois lados.
        let cover = image::load_from_memory(&book.cover).unwrap().into_luma8();
        let (width, height) = cover.dimensions();
        assert!(width > height, "{width}x{height}");
        let tone = |x| cover.get_pixel(x, height / 2)[0];
        assert!(tone(width / 4).abs_diff(LEFT) <= 8);
        assert!(tone(width * 3 / 4).abs_diff(RIGHT) <= 8);
    }
}

#[test]
fn every_format_advances_in_the_chosen_direction() {
    for (direction, progression) in [
        (ReadingDirection::RightToLeft, "rtl"),
        (ReadingDirection::LeftToRight, "ltr"),
    ] {
        for format in [Format::Mobi, Format::Azw3, Format::Epub] {
            let sandbox = sandbox(direction, DoublePages::Split);

            let book = convert(&sandbox, format);

            assert_eq!(book.page_progression, progression, "{format:?}");
            assert_eq!(book.pages.len(), 4, "{format:?}");
        }
    }
}

#[test]
fn a_chapter_after_a_double_page_starts_at_the_right_page() {
    let single = image(SINGLE, 60, 80, ImageFormat::Png);
    for format in [Format::Mobi, Format::Epub] {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz(
            "c.cbz",
            &[("A/1.png", spread()), ("B/1.png", single.clone())],
        );

        let book = match sandbox.convert_to(&source, format).pop() {
            Some(Event::Completed { book, .. }) => book,
            other => panic!("esperava um Livro, veio {other:?}"),
        };

        let book = if format == Format::Epub {
            read_epub(&book)
        } else {
            read_mobi(&book)
        };
        assert_eq!(book.chapters, [("A".into(), 0), ("B".into(), 2)]);
    }
}

#[test]
fn original_neither_splits_nor_rotates_but_still_follows_the_direction() {
    for double_pages in [DoublePages::Split, DoublePages::SplitAndRotate] {
        let sandbox = sandbox(ReadingDirection::LeftToRight, double_pages);
        sandbox.select("original");
        let jpeg = image(SINGLE, 120, 80, ImageFormat::Jpeg);
        let source = sandbox.cbz("o.cbz", &[("1.jpg", jpeg.clone())]);

        let book = match sandbox.convert(&source).pop() {
            Some(Event::Completed { book, .. }) => book,
            other => panic!("esperava um Livro, veio {other:?}"),
        };

        let book = read_mobi(&book);
        assert_eq!(book.pages, [without_density(&jpeg)]);
        assert_eq!(book.page_progression, "ltr");
    }
}

#[test]
fn both_choices_are_remembered_without_undoing_each_other() {
    let sandbox = sandbox(ReadingDirection::LeftToRight, DoublePages::SplitAndRotate);

    let events = sandbox.execute(Command::LoadSettings);

    let [Event::Settings { settings, .. }] = events.as_slice() else {
        panic!("esperava as configurações, veio {events:?}");
    };
    assert_eq!(
        *settings,
        Settings {
            profile: "paperwhite-2018".into(),
            reading_direction: ReadingDirection::LeftToRight,
            double_pages: DoublePages::SplitAndRotate,
            adjustments: NO_ADJUSTMENTS,
            ..Settings::default()
        }
    );
}

#[test]
fn a_choice_that_cannot_be_saved_is_refused() {
    let sandbox = Sandbox::new();
    // Um arquivo no lugar da pasta de dados impede a gravação.
    sandbox.file("dados", b"");

    let events = sandbox.execute(Command::SetDoublePages {
        double_pages: DoublePages::Rotate,
    });

    assert!(
        matches!(events.as_slice(), [Event::Rejected { .. }]),
        "{events:?}"
    );
}

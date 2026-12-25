//! Título, série, volume e Capa: de onde vêm, como são corrigidos e como
//! aparecem no Livro.

mod support;

use std::path::Path;

use support::{
    Book, Sandbox, add, convert_queue, image, jpeg, read_azw3, read_epub, read_mobi, run,
};
use tanko_core::{
    Adjustments, Command, Core, CoverChoice, Details, Event, Format, Info, ReadingDirection,
};

type Read = fn(&Path) -> Book;

const FORMATS: [(Format, Read, &str); 3] = [
    (Format::Mobi, read_mobi, "mobi"),
    (Format::Azw3, read_azw3, "azw3"),
    (Format::Epub, read_epub, "epub"),
];

fn details(title: &str, series: &str, volume: Option<u32>) -> Details {
    Details {
        title: title.into(),
        series: series.into(),
        volume,
        ..Details::default()
    }
}

/// O que o núcleo diz do Livro quando a Fonte entra na Fila.
fn added(core: &Core, source: &Path) -> Info {
    match add(core, &[source]).into_iter().next() {
        Some(Event::Added { info, .. }) => info,
        other => panic!("não entrou na Fila: {other:?}"),
    }
}

fn comic_info(fields: &str) -> Vec<u8> {
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo>{fields}</ComicInfo>")
        .into_bytes()
}

fn edited(events: &[Event]) -> &Info {
    match events {
        [Event::Edited { info, .. }] => info,
        other => panic!("sem edição: {other:?}"),
    }
}

/// O tom no centro de uma imagem.
fn tone(jpeg: &[u8]) -> u8 {
    let gray = ::image::load_from_memory(jpeg).unwrap().to_luma8();
    gray.get_pixel(gray.width() / 2, gray.height() / 2)[0]
}

fn assert_tone(jpeg: &[u8], expected: u8) {
    let found = tone(jpeg);
    assert!(
        found.abs_diff(expected) <= 4,
        "tom {found}, esperado {expected}"
    );
}

/// Uma imagem mais larga que alta, com um tom em cada metade.
fn spread(left: u8, right: u8) -> Vec<u8> {
    let image = ::image::RgbImage::from_fn(120, 80, |x, _| {
        ::image::Rgb([if x < 60 { left } else { right }; 3])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut data, ::image::ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

#[test]
fn the_name_of_the_source_gives_title_series_and_volume() {
    let cases = [
        (
            "One Piece v01",
            "One Piece",
            "One Piece",
            Some(1),
            "One Piece v01",
        ),
        // O site que assina o arquivo sai do nome.
        (
            "Site-Zip.info_Obra Longa v02",
            "Obra Longa",
            "Obra Longa",
            Some(2),
            "Obra Longa v02",
        ),
        (
            "www.site.com - Obra Longa vol 01-06",
            "Obra Longa vol 01-06",
            "",
            None,
            "Obra Longa vol 01-06",
        ),
        (
            "One_Piece_v12",
            "One Piece",
            "One Piece",
            Some(12),
            "One Piece v12",
        ),
        (
            "Berserk Vol. 3 (2004) [Digital]",
            "Berserk",
            "Berserk",
            Some(3),
            "Berserk v03",
        ),
        (
            "Vagabond Volume 10",
            "Vagabond",
            "Vagabond",
            Some(10),
            "Vagabond v10",
        ),
        (
            "Akira - v02 - Akira II",
            "Akira II",
            "Akira",
            Some(2),
            "Akira v02 - Akira II",
        ),
        // Sem um volume reconhecível, o nome inteiro é o título.
        ("Devolve 2", "Devolve 2", "", None, "Devolve 2"),
        ("v01", "v01", "", None, "v01"),
        (
            "Chainsaw Man 097 (Digital)",
            "Chainsaw Man 097 (Digital)",
            "",
            None,
            "Chainsaw Man 097 (Digital)",
        ),
    ];
    for (stem, title, series, volume, name) in cases {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz(&format!("{stem}.cbz"), &[("1.jpg", jpeg(10))]);

        let info = added(&sandbox.core(), &source);

        assert_eq!(info.details, details(title, series, volume), "{stem}");
        assert_eq!(info.name, name, "{stem}");
    }
}

#[test]
fn comic_info_wins_over_the_name_and_reaches_the_book() {
    let xml = comic_info(
        "<Title>Romance Dawn</Title><Series>One Piece &amp; Cia</Series><Volume>3</Volume>",
    );
    for (format, read, extension) in FORMATS {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz(
            "qualquer v09.cbz",
            &[
                ("Livro/ComicInfo.xml", xml.clone()),
                ("Livro/1.jpg", jpeg(10)),
            ],
        );
        let core = sandbox.core();

        let info = added(&core, &source);
        run(&core, Command::ConvertQueue { format });

        assert_eq!(
            info.details,
            details("Romance Dawn", "One Piece & Cia", Some(3))
        );
        let name = "One Piece & Cia v03 - Romance Dawn";
        let book = sandbox.books().join(format!("{name}.{extension}"));
        assert_eq!(read(&book).title, name);
    }
}

#[test]
fn what_comic_info_leaves_out_comes_from_the_name() {
    let sandbox = Sandbox::new();
    let folder = sandbox.dir.path().join("Monster v04");
    sandbox.file("Monster v04/1.jpg", &jpeg(10));
    // Em UTF-16, como alguns programas gravam, e com o ano no lugar do volume.
    let xml = "<ComicInfo><Series>Monster Perfect</Series><Volume>2019</Volume></ComicInfo>";
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(xml.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    sandbox.file("Monster v04/comicinfo.XML", &utf16);

    let info = added(&sandbox.core(), &folder);

    assert_eq!(
        info.details,
        details("Monster Perfect", "Monster Perfect", Some(4))
    );
}

#[test]
fn the_comic_info_of_one_chapter_does_not_name_the_book() {
    let sandbox = Sandbox::new();
    let xml = comic_info("<Title>Só este capítulo</Title>");
    let source = sandbox.cbz(
        "Obra.cbz",
        &[
            ("Cap 1/ComicInfo.xml", xml),
            ("Cap 1/1.jpg", jpeg(10)),
            ("Cap 2/1.jpg", jpeg(20)),
        ],
    );

    assert_eq!(
        added(&sandbox.core(), &source).details,
        details("Obra", "", None)
    );
}

#[test]
fn an_invalid_comic_info_does_not_stop_the_conversion() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "Obra v2.cbz",
        &[
            ("ComicInfo.xml", b"<ComicInfo><Title>sem fim".to_vec()),
            ("1.jpg", jpeg(10)),
        ],
    );
    let core = sandbox.core();

    let info = added(&core, &source);
    let events = convert_queue(&core);

    assert_eq!(info.details, details("Obra", "Obra", Some(2)));
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["Obra v02.mobi"]);
}

#[test]
fn corrections_reach_every_format_and_survive_reopening() {
    for (format, read, extension) in FORMATS {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz("errado.cbz", &[("1.jpg", jpeg(10))]);
        let core = sandbox.core();
        add(&core, &[&source]);

        let events = run(
            &core,
            Command::Edit {
                id: 1,
                details: details("  Título certo ", "Série", Some(7)),
            },
        );
        assert_eq!(
            edited(&events).details,
            details("Título certo", "Série", Some(7))
        );
        drop(core);
        let core = sandbox.core();
        let restored = run(&core, Command::Restore);
        run(&core, Command::ConvertQueue { format });

        let name = "Série v07 - Título certo";
        assert!(matches!(&restored[..], [Event::Added { info, .. }] if info.name == name));
        let book = sandbox.books().join(format!("{name}.{extension}"));
        assert_eq!(read(&book).title, name);
    }
}

#[test]
fn an_empty_title_goes_back_to_the_name_of_the_source() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("Obra.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&source]);

    let events = run(
        &core,
        Command::Edit {
            id: 1,
            details: details(" ", "", None),
        },
    );

    assert_eq!(edited(&events).details.title, "Obra");
}

#[test]
fn a_finished_book_cannot_be_edited() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("a.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);

    let edit = Command::Edit {
        id: 1,
        details: details("Outro", "", None),
    };
    assert_eq!(run(&core, edit), []);
}

#[test]
fn corrections_stay_when_the_source_is_located() {
    let sandbox = Sandbox::new();
    let old = sandbox.cbz("a.cbz", &[("1.jpg", jpeg(10))]);
    let new = sandbox.cbz("b v3.cbz", &[("1.jpg", jpeg(10))]);
    let core = sandbox.core();
    add(&core, &[&old]);
    run(
        &core,
        Command::Edit {
            id: 1,
            details: details("Meu título", "", None),
        },
    );

    let events = run(
        &core,
        Command::Locate {
            id: 1,
            sources: vec![new],
        },
    );

    assert!(matches!(&events[..], [Event::Located { info, .. }] if info.name == "Meu título"));
}

#[test]
fn the_cover_can_be_another_image_of_the_source() {
    for (format, read, extension) in FORMATS {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz(
            "a.cbz",
            &[
                ("1.jpg", jpeg(40)),
                ("2.jpg", jpeg(120)),
                ("3.jpg", jpeg(200)),
            ],
        );
        let core = sandbox.core();
        add(&core, &[&source]);

        let images = run(&core, Command::ListImages { id: 1 });
        let [Event::Images { images, .. }] = &images[..] else {
            panic!("sem imagens: {images:?}");
        };
        let chosen = Some(images[2].key.clone());
        let events = run(
            &core,
            Command::SetCover {
                id: 1,
                cover: CoverChoice::Page {
                    image: images[2].key.clone(),
                },
            },
        );
        assert_eq!(edited(&events).cover, chosen);
        run(&core, Command::ConvertQueue { format });

        let book = read(&sandbox.books().join(format!("a.{extension}")));
        assert_tone(&book.cover, 200);
        // A leitura continua como era.
        assert_eq!(book.pages.len(), 3, "{extension}");
        for (page, expected) in book.pages.iter().zip([40, 120, 200]) {
            assert_tone(page, expected);
        }
    }
}

#[test]
fn a_cover_in_a_double_page_is_only_its_front_half() {
    // A sobrecapa aberta: no mangá a frente é a metade esquerda.
    let cases = [
        (ReadingDirection::RightToLeft, 40),
        (ReadingDirection::LeftToRight, 200),
    ];
    for (direction, front) in cases {
        for profile in [None, Some("original")] {
            for (format, read, extension) in FORMATS {
                let sandbox = Sandbox::new();
                if let Some(profile) = profile {
                    sandbox.select(profile);
                }
                sandbox.execute(Command::SetReadingDirection { direction });
                // Sem contraste, para os tons chegarem como são.
                sandbox.execute(Command::SetAdjustments {
                    adjustments: Adjustments {
                        contrast: false,
                        ..Adjustments::default()
                    },
                });
                let single = image(90, 60, 80, ::image::ImageFormat::Png);
                let source = sandbox.cbz(
                    "a.cbz",
                    &[
                        ("1.png", spread(40, 200)),
                        ("2.png", single.clone()),
                        ("3.png", single),
                    ],
                );

                sandbox.convert_to(&source, format);

                let book = read(&sandbox.books().join(format!("a.{extension}")));
                assert_tone(&book.cover, front);
                let cover = ::image::load_from_memory(&book.cover).unwrap();
                assert!(cover.width() < cover.height(), "Capa espremida");
            }
        }
    }
}

#[test]
fn a_cover_that_left_the_source_gives_way_to_the_first_image() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("a.cbz", &[("1.jpg", jpeg(40)), ("2.jpg", jpeg(200))]);
    let core = sandbox.core();
    add(&core, &[&source]);
    run(
        &core,
        Command::SetCover {
            id: 1,
            cover: CoverChoice::Page {
                image: "2.jpg".into(),
            },
        },
    );
    sandbox.cbz("a.cbz", &[("1.jpg", jpeg(40))]);

    convert_queue(&core);

    assert_tone(&read_mobi(&sandbox.books().join("a.mobi")).cover, 40);
}

#[test]
fn loose_images_with_the_same_name_can_each_be_the_cover() {
    let sandbox = Sandbox::new();
    let first = sandbox.file("x/1.jpg", &jpeg(40));
    let second = sandbox.file("y/1.jpg", &jpeg(200));
    let core = sandbox.core();
    add(&core, &[&first, &second]);
    let images = run(&core, Command::ListImages { id: 1 });
    let [Event::Images { images, .. }] = &images[..] else {
        panic!("sem imagens: {images:?}");
    };
    assert_ne!(images[0].key, images[1].key);

    run(
        &core,
        Command::SetCover {
            id: 1,
            cover: CoverChoice::Page {
                image: images[1].key.clone(),
            },
        },
    );
    convert_queue(&core);

    assert_tone(&read_mobi(&sandbox.books().join("x.mobi")).cover, 200);
}

#[test]
fn thumbnails_show_the_image_as_a_cover() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "a.cbz",
        &[
            ("1.jpg", image(90, 600, 800, ::image::ImageFormat::Jpeg)),
            ("2.png", spread(40, 200)),
        ],
    );
    let core = sandbox.core();
    add(&core, &[&source]);
    let thumbnail = |image: Option<&str>| {
        let events = run(
            &core,
            Command::Thumbnail {
                id: 1,
                cover: image.map(|image| CoverChoice::Page {
                    image: image.into(),
                }),
            },
        );
        let [Event::Thumbnail { jpeg, .. }] = &events[..] else {
            panic!("sem miniatura: {events:?}");
        };
        use base64::{Engine, engine::general_purpose::STANDARD};
        ::image::load_from_memory(&STANDARD.decode(jpeg).unwrap())
            .unwrap()
            .to_luma8()
    };

    let cover = thumbnail(None);
    let half = thumbnail(Some("2.png"));

    assert_eq!(cover.dimensions(), (192, 256));
    assert!(cover.get_pixel(96, 128)[0].abs_diff(90) <= 4);
    assert!(half.width() < half.height());
    assert!(half.get_pixel(half.width() / 2, 0)[0].abs_diff(40) <= 4);
}

#[test]
fn the_thumbnail_of_a_landscape_book_shows_the_whole_image() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("a.cbz", &[("1.png", spread(40, 200))]);
    let core = sandbox.core();
    add(&core, &[&source]);

    let events = run(&core, Command::Thumbnail { id: 1, cover: None });

    let [Event::Thumbnail { jpeg, .. }] = &events[..] else {
        panic!("sem miniatura: {events:?}");
    };
    use base64::{Engine, engine::general_purpose::STANDARD};
    let jpeg = STANDARD.decode(jpeg).unwrap();
    let thumbnail = ::image::load_from_memory(&jpeg).unwrap();
    assert_eq!((thumbnail.width(), thumbnail.height()), (192, 128));
}

#[test]
fn a_source_that_cannot_be_read_has_no_preview() {
    let sandbox = Sandbox::new();
    let source = sandbox.file("a.cbz", b"isto nao e um zip");
    let core = sandbox.core();
    add(&core, &[&source]);

    let events = run(&core, Command::ListImages { id: 1 });

    assert!(matches!(events[..], [Event::PreviewFailed { id: 1, .. }]));
}

/// Converte a Fonte no Formato e devolve o autor gravado no Livro.
fn author_in(sandbox: &Sandbox, source: &Path, format: Format, read: Read) -> String {
    let core = sandbox.core();
    add(&core, &[source]);
    let events = run(&core, Command::ConvertQueue { format });
    let book = events.iter().find_map(|event| match event {
        Event::Completed { book, .. } => Some(book.clone()),
        _ => None,
    });
    read(&book.expect("não converteu")).author
}

#[test]
fn the_author_comes_from_comic_info_and_wins_over_the_name() {
    let cases = [
        (
            "<Writer>Autora &amp; Cia</Writer><Penciller>Desenho</Penciller>",
            "Autora & Cia",
        ),
        ("<Penciller>Desenho</Penciller>", "Desenho"),
    ];
    for (xml, author) in cases {
        for (format, read, _) in FORMATS {
            let sandbox = Sandbox::new();
            let source = sandbox.cbz(
                "[Outro] Obra.cbz",
                &[("ComicInfo.xml", comic_info(xml)), ("1.jpg", jpeg(10))],
            );
            assert_eq!(author_in(&sandbox, &source, format, read), author);
        }
    }
}

#[test]
fn brackets_at_the_start_of_the_name_give_the_author() {
    let cases = [
        ("[Fulana] Obra v02", "Obra", "Obra", Some(2), "Fulana"),
        ("[Fulana_Silva]_Obra", "Obra", "", None, "Fulana Silva"),
        // Um número, ou colchetes sem mais nada, não são autor.
        ("[2019] Obra", "[2019] Obra", "", None, ""),
        ("[Obra]", "[Obra]", "", None, ""),
    ];
    for (stem, title, series, volume, author) in cases {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz(&format!("{stem}.cbz"), &[("1.jpg", jpeg(10))]);

        let info = added(&sandbox.core(), &source);

        let expected = Details {
            author: author.into(),
            ..details(title, series, volume)
        };
        assert_eq!(info.details, expected, "{stem}");
    }
}

#[test]
fn a_book_without_an_author_is_signed_by_the_app() {
    for (format, read, _) in FORMATS {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz("Obra.cbz", &[("1.jpg", jpeg(10))]);
        assert_eq!(author_in(&sandbox, &source, format, read), "Tankō");
    }
}

#[test]
fn a_typed_author_reaches_every_format_and_survives_reopening() {
    for (format, read, extension) in FORMATS {
        let sandbox = Sandbox::new();
        let source = sandbox.cbz("Obra.cbz", &[("1.jpg", jpeg(10))]);
        let core = sandbox.core();
        add(&core, &[&source]);
        run(
            &core,
            Command::Edit {
                id: 1,
                details: Details {
                    author: "  Fulana  de Tal ".into(),
                    ..details("Obra", "", None)
                },
            },
        );
        drop(core);
        let core = sandbox.core();
        run(&core, Command::Restore);
        run(&core, Command::ConvertQueue { format });

        let book = sandbox.books().join(format!("Obra.{extension}"));
        assert_eq!(read(&book).author, "Fulana de Tal");
    }
}

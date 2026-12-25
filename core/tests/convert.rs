mod support;

use std::path::{Path, PathBuf};

use image::ImageFormat;
use support::{
    Sandbox, add, convert_answering, image, jpeg, read_azw3, read_epub, read_mobi, without_density,
};
use tanko_core::{Choice, Command, Error, Event, Format, SendToKindle, Settings};

/// O JPEG de [`jpeg`] como ele deve aparecer no Livro.
fn page(shade: u8) -> Vec<u8> {
    without_density(&jpeg(shade))
}

/// O que aconteceu com o último Livro, sem a porcentagem da conversão.
fn outcome(events: &[Event]) -> Option<&Event> {
    let overall = |e: &&Event| matches!(e, Event::Overall { .. });
    events.iter().rev().find(|e| !overall(e))
}

fn book(events: &[Event]) -> PathBuf {
    match outcome(events) {
        Some(Event::Completed { book, .. }) => book.clone(),
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

fn failure(events: &[Event]) -> Error {
    match outcome(events) {
        Some(Event::Failed { error, .. }) => error.clone(),
        other => panic!("esperava uma falha, veio {other:?}"),
    }
}

#[test]
fn a_cbz_becomes_a_right_to_left_fixed_layout_mobi() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz(
        "Meu Mangá & Cia v01.cbz",
        &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(90))],
    );

    let path = book(&sandbox.convert(&source));

    assert_eq!(path, sandbox.books().join("Meu Mangá & Cia v01.mobi"));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.title, "Meu Mangá & Cia v01");
    assert!(mobi.fixed_layout);
    assert_eq!(mobi.page_progression, "rtl");
    assert_eq!(mobi.cover, page(10));
    assert_eq!(mobi.pages, [page(10), page(90)]);
}

#[test]
fn pages_follow_natural_order_and_other_files_are_ignored() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz(
        "ordem.cbz",
        &[
            ("cap 10/1.jpg", jpeg(200)),
            ("cap 2/10.jpg", jpeg(150)),
            ("cap 2/2.JPG", jpeg(100)),
            ("cap 2/010b.jpg", jpeg(170)),
            ("cap 2/1.jpeg", jpeg(50)),
            ("ComicInfo.xml", b"<ComicInfo/>".to_vec()),
            ("Thumbs.db", b"lixo".to_vec()),
            ("__MACOSX/cap 2/._1.jpg", b"lixo".to_vec()),
            (".oculta.jpg", b"lixo".to_vec()),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(
        mobi.pages,
        [page(50), page(100), page(150), page(170), page(200)]
    );
}

#[test]
fn other_image_types_enter_as_jpeg() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz(
        "tipos.cbz",
        &[
            ("1.png", image(40, 60, 80, ImageFormat::Png)),
            ("2.webp", image(80, 60, 80, ImageFormat::WebP)),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(mobi.pages.len(), 2);
    for page in &mobi.pages {
        assert_eq!(image::guess_format(page).unwrap(), ImageFormat::Jpeg);
    }
}

#[test]
fn a_large_double_page_still_converts() {
    // Ruído não comprime: passa do limite de 128 KB por imagem da biblioteca.
    let mut state = 1u32;
    let noise = image::RgbImage::from_fn(1600, 1200, |_, _| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        image::Rgb([(state >> 24) as u8; 3])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    noise.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    let sandbox = Sandbox::new();
    // As outras em retrato, para o livro não ser em paisagem.
    let source = sandbox.cbz(
        "grande.cbz",
        &[
            ("1.jpg", data.into_inner()),
            ("2.jpg", jpeg(10)),
            ("3.jpg", jpeg(20)),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    // Uma Página por metade, e as duas simples.
    assert_eq!(mobi.pages.len(), 4);
}

#[test]
fn the_source_stays_byte_for_byte_identical() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("intacta.cbz", &[("1.jpg", jpeg(10))]);
    let before = std::fs::read(&source).unwrap();

    book(&sandbox.convert(&source));

    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
fn an_existing_book_is_never_overwritten_and_nothing_partial_is_left() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("n.cbz", &[("1.jpg", jpeg(10))]);
    let first = book(&sandbox.convert(&source));
    std::fs::write(&first, b"do usuario").unwrap();

    let core = sandbox.core();
    add(&core, &[&source]);
    let second = book(&convert_answering(&core, |_| (Choice::KeepBoth, false)));

    assert_eq!(second, sandbox.books().join("n (2).mobi"));
    assert_eq!(std::fs::read(&first).unwrap(), b"do usuario");
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["n (2).mobi", "n.mobi"]
    );
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn internal_paths_cannot_write_outside_the_work_area() {
    let sandbox = Sandbox::new();
    let outside = sandbox.dir.path().join("fora.jpg");
    let absolute = outside.to_string_lossy().into_owned();
    let source = sandbox.cbz(
        "malicioso.cbz",
        &[
            ("../../fora.jpg", jpeg(10)),
            ("..\\..\\fora.jpg", jpeg(20)),
            (absolute.as_str(), jpeg(30)),
        ],
    );

    book(&sandbox.convert(&source));

    assert!(!outside.exists());
    assert_eq!(
        Sandbox::files_in(sandbox.dir.path()),
        ["dados", "livros", "malicioso.cbz", "trabalho"]
    );
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn a_source_that_cannot_become_a_book_says_why_and_leaves_nothing() {
    let sandbox = Sandbox::new();
    let missing = sandbox.dir.path().join("sumiu.cbz");
    let video = sandbox.dir.path().join("a.mp4");
    std::fs::write(&video, b"ftyp").unwrap();
    let broken = sandbox.dir.path().join("quebrado.cbz");
    std::fs::write(&broken, b"isto nao e um zip").unwrap();
    let empty = sandbox.cbz("vazio.cbz", &[("leia.txt", b"oi".to_vec())]);
    let gif = sandbox.cbz(
        "gif.cbz",
        &[("1.jpg", jpeg(1)), ("2.gif", b"GIF89a".to_vec())],
    );
    let corrupt = sandbox.cbz(
        "ruim.cbz",
        &[("1.jpg", jpeg(1)), ("2.jpg", jpeg(2)[..40].to_vec())],
    );

    let why = |source: &std::path::Path| failure(&sandbox.convert(source));

    assert_eq!(why(&missing), Error::SourceNotFound);
    assert_eq!(why(&video), Error::UnsupportedSource);
    assert!(matches!(why(&broken), Error::UnreadableSource { .. }));
    assert_eq!(why(&empty), Error::NoImages);
    assert_eq!(
        why(&gif),
        Error::UnsupportedImage {
            name: "2.gif".into()
        }
    );
    assert_eq!(
        why(&corrupt),
        Error::CorruptImages {
            names: vec!["2.jpg".into()]
        }
    );
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

/// Os nomes dos Capítulos e onde começam.
fn chapters(list: &[(&str, usize)]) -> Vec<(String, usize)> {
    list.iter().map(|(l, p)| (l.to_string(), *p)).collect()
}

#[test]
fn a_zip_becomes_a_book() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz("Vol 3.zip", &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(90))]);

    let path = book(&sandbox.convert(&source));

    assert_eq!(path, sandbox.books().join("Vol 3.mobi"));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.pages, [page(10), page(90)]);
    assert_eq!(mobi.chapters, chapters(&[("Vol 3", 0)]));
}

#[test]
fn subfolders_of_an_archive_become_chapters_in_natural_order() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz(
        "serie.zip",
        &[
            ("Série/Cap 10/1.jpg", jpeg(200)),
            ("Série/Cap 2/1.jpg", jpeg(50)),
            ("Série/Cap 2/2.jpg", jpeg(100)),
            ("Série/Cap 2/extras & cia/1.jpg", jpeg(150)),
        ],
    );

    let mobi = read_mobi(&book(&sandbox.convert(&source)));

    assert_eq!(mobi.pages, [page(50), page(100), page(150), page(200)]);
    assert_eq!(
        mobi.chapters,
        chapters(&[("Cap 2", 0), ("Cap 2 / extras & cia", 2), ("Cap 10", 3)])
    );
}

#[test]
fn a_folder_becomes_a_book_with_its_subfolders_as_chapters() {
    let sandbox = Sandbox::original();
    sandbox.file("Vol. 1/0.jpg", &jpeg(10));
    sandbox.file("Vol. 1/10/1.jpg", &jpeg(150));
    sandbox.file("Vol. 1/2/1.jpg", &jpeg(50));
    sandbox.file("Vol. 1/2/2.png", &image(100, 60, 80, ImageFormat::Png));
    sandbox.file("Vol. 1/2/Thumbs.db", b"lixo");
    sandbox.file("Vol. 1/.oculta/1.jpg", b"lixo");

    let path = book(&sandbox.convert(&sandbox.dir.path().join("Vol. 1")));

    assert_eq!(path, sandbox.books().join("Vol. 1.mobi"));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.pages.len(), 4);
    assert_eq!(
        [&mobi.pages[0], &mobi.pages[1], &mobi.pages[3]],
        [&page(10), &page(50), &page(150)]
    );
    // A primeira imagem está fora das subpastas e fica sob o título do Livro.
    assert_eq!(
        mobi.chapters,
        chapters(&[("Vol. 1", 0), ("2", 1), ("10", 3)])
    );
}

#[test]
fn images_dropped_together_form_a_single_source() {
    let sandbox = Sandbox::original();
    let paths = [
        sandbox.file("Capítulo 7/10.jpg", &jpeg(150)),
        sandbox.file("Capítulo 7/2.jpg", &jpeg(50)),
        sandbox.file("Capítulo 7/desktop.ini", b"lixo"),
    ];

    let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let path = book(&sandbox.convert_together(&paths));
    assert_eq!(path, sandbox.books().join("Capítulo 7.mobi"));
    let mobi = read_mobi(&path);
    assert_eq!(mobi.pages, [page(50), page(150)]);
    assert_eq!(mobi.chapters, chapters(&[("Capítulo 7", 0)]));
}

#[test]
fn each_archive_or_folder_in_a_gesture_is_its_own_source() {
    let sandbox = Sandbox::new();
    let zip = sandbox.cbz("a.zip", &[("1.jpg", jpeg(10))]);
    let first = sandbox.file("soltas/1.jpg", &jpeg(20));
    let folder = sandbox.file("pasta/1.jpg", &jpeg(30));
    let folder = folder.parent().unwrap().to_path_buf();
    let second = sandbox.file("soltas/2.jpg", &jpeg(40));

    let events = add(&sandbox.core(), &[&zip, &second, &folder, &first]);

    let books: Vec<(String, PathBuf)> = events
        .into_iter()
        .filter_map(|e| match e {
            Event::Added { info, source, .. } => Some((info.name, source)),
            _ => None,
        })
        .collect();
    assert_eq!(
        books,
        [
            ("a".into(), zip),
            ("pasta".into(), folder),
            ("soltas".into(), first.clone()),
        ]
    );
    // Uma imagem só dá o próprio nome ao Livro.
    let alone = book(&sandbox.convert(&first));
    assert_eq!(alone, sandbox.books().join("1.mobi"));
}

#[test]
fn every_kind_of_source_says_why_it_was_refused() {
    let sandbox = Sandbox::new();
    let empty_folder = sandbox.dir.path().join("vazia");
    std::fs::create_dir(&empty_folder).unwrap();
    let empty_zip = sandbox.cbz("vazio.zip", &[]);
    let zero_bytes = sandbox.file("zero.cbz", b"");
    let locked = sandbox.locked_zip("senha.zip", "1.jpg", &jpeg(10));
    let rar = sandbox.file("a.cbr", b"Rar!");
    let text = sandbox.file("leia.txt", b"oi");
    let gif = sandbox.file("anim.gif", b"GIF89a");
    sandbox.file("com-gif/cap/2.gif", b"GIF89a");
    let broken = sandbox.file("ruim/1.jpg", &jpeg(1)[..40]);

    let why = |source: &std::path::Path| failure(&sandbox.convert(source));

    assert_eq!(why(&empty_folder), Error::NoImages);
    assert_eq!(why(&empty_zip), Error::NoImages);
    assert_eq!(why(&zero_bytes), Error::NoImages);
    assert_eq!(why(&locked), Error::PasswordProtected);
    assert!(matches!(why(&rar), Error::UnreadableSource { .. }));
    // Sozinho, até o lixo do sistema é recusado com explicação.
    assert_eq!(why(&text), Error::UnsupportedSource);
    assert_eq!(
        why(&gif),
        Error::UnsupportedImage {
            name: "anim.gif".into()
        }
    );
    assert_eq!(
        why(&sandbox.dir.path().join("com-gif")),
        Error::UnsupportedImage {
            name: "cap/2.gif".into()
        }
    );
    assert_eq!(
        why(broken.parent().unwrap()),
        Error::NoReadableImages {
            names: vec!["1.jpg".into()]
        }
    );
    assert_eq!(
        why(&sandbox.dir.path().join("sumiu.jpg")),
        Error::SourceNotFound
    );
    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

fn send_to_kindle(events: &[Event]) -> Option<SendToKindle> {
    match events.last() {
        Some(Event::Completed { send_to_kindle, .. }) => *send_to_kindle,
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

#[test]
fn the_same_source_keeps_cover_index_layout_and_direction_in_every_format() {
    let sandbox = Sandbox::original();
    let source = sandbox.cbz(
        "Três & Três.cbz",
        &[("Cap 1/1.jpg", jpeg(10)), ("Cap 2 & fim/1.jpg", jpeg(90))],
    );
    type Read = fn(&Path) -> support::Book;
    let formats: [(Format, &str, Read, Vec<Vec<u8>>); 3] = [
        (Format::Mobi, "mobi", read_mobi, vec![page(10), page(90)]),
        (Format::Azw3, "azw3", read_azw3, vec![page(10), page(90)]),
        // No EPUB as imagens são as da Fonte, sem a passagem pelo conversor.
        (Format::Epub, "epub", read_epub, vec![jpeg(10), jpeg(90)]),
    ];

    for (format, extension, read, expected) in formats {
        let events = sandbox.convert_to(&source, format);

        let path = book(&events);
        assert_eq!(
            path,
            sandbox.books().join(format!("Três & Três.{extension}"))
        );
        assert_eq!(
            send_to_kindle(&events),
            (format == Format::Epub).then_some(SendToKindle::Accepted)
        );
        let read = read(&path);
        assert_eq!(read.title, "Três & Três", "{extension}");
        assert!(read.fixed_layout, "{extension}");
        assert_eq!(
            read.chapters,
            chapters(&[("Cap 1", 0), ("Cap 2 & fim", 1)]),
            "{extension}"
        );
        assert_eq!(read.page_progression, "rtl", "{extension}");
        assert_eq!(read.cover, expected[0], "{extension}");
        assert_eq!(read.pages, expected, "{extension}");
    }
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn the_kindle_index_lists_chapters_and_not_pages() {
    let sandbox = Sandbox::original();
    let with_chapters = sandbox.cbz(
        "dois.cbz",
        &[
            ("Cap 1/1.jpg", jpeg(10)),
            ("Cap 1/2.jpg", jpeg(20)),
            ("Cap 2/1.jpg", jpeg(30)),
            ("Cap 2/2.jpg", jpeg(40)),
        ],
    );
    // Sem Capítulos, sobra só a entrada do próprio Livro.
    let without = sandbox.cbz("um.cbz", &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(20))]);
    type Read = fn(&Path) -> support::Book;
    let formats: [(Format, Read); 2] = [(Format::Mobi, read_mobi), (Format::Azw3, read_azw3)];

    for (format, read) in formats {
        let index = |source| read(&book(&sandbox.convert_to(source, format))).chapters;
        assert_eq!(
            index(&with_chapters),
            chapters(&[("Cap 1", 0), ("Cap 2", 2)])
        );
        assert_eq!(index(&without), chapters(&[("um", 0)]));
    }
}

#[test]
fn an_epub_over_200_mb_comes_out_in_parts_that_send_to_kindle_takes() {
    // O que vem depois do fim do JPEG é ignorado ao ler, mas pesa no arquivo.
    let mut heavy = jpeg(10);
    heavy.resize(101 * 1000 * 1000, 0);
    let sandbox = Sandbox::original();
    let source = sandbox.cbz("pesado.cbz", &[("1.jpg", heavy.clone()), ("2.jpg", heavy)]);

    let events = sandbox.convert_to(&source, Format::Epub);

    assert_eq!(send_to_kindle(&events), Some(SendToKindle::Accepted));
    let books = sandbox.books();
    let parts = ["pesado (1 de 2).epub", "pesado (2 de 2).epub"];
    assert_eq!(Sandbox::files_in(&books), parts);
    for part in parts {
        assert!(std::fs::metadata(books.join(part)).unwrap().len() <= 200 * 1000 * 1000);
    }
}

#[test]
fn the_chosen_format_is_remembered() {
    let sandbox = Sandbox::new();
    let settings = |format| {
        [Event::Settings {
            settings: Settings {
                format,
                ..Settings::default()
            },
            folder: sandbox.books(),
        }]
    };
    assert_eq!(
        sandbox.execute(Command::LoadSettings),
        settings(Format::Mobi)
    );

    let saved = sandbox.execute(Command::SetFormat {
        format: Format::Epub,
    });

    assert_eq!(saved, settings(Format::Epub));
    assert_eq!(
        sandbox.execute(Command::LoadSettings),
        settings(Format::Epub)
    );
}

#[test]
fn unreadable_settings_fall_back_to_the_defaults() {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.data()).unwrap();
    std::fs::write(sandbox.data().join("configuracoes.json"), b"{ quebrado").unwrap();

    assert_eq!(
        sandbox.execute(Command::LoadSettings),
        [Event::Settings {
            settings: Settings::default(),
            folder: sandbox.books()
        }]
    );
}

#[test]
fn screentone_pages_keep_the_screen_size_in_mobi_and_azw3() {
    // Retícula com grão: na resolução do aparelho, só cabe no limite de 128 KB
    // por imagem da biblioteca com qualidade JPEG bem baixa.
    let mut state = 1u32;
    let tone = image::GrayImage::from_fn(1072, 1448, |x, y| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let dot = if (x / 2 + y / 2) % 2 == 0 { 90 } else { 150 };
        image::Luma([match y {
            // Preto e branco puros, para o contraste automático não mexer.
            0..100 => 0,
            100..200 => 255,
            _ => dot + ((state >> 24) % 16) as u8,
        }])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    tone.write_to(&mut data, ImageFormat::Png).unwrap();
    let data = data.into_inner();

    for (format, read) in [
        (Format::Mobi, read_mobi as fn(&Path) -> _),
        (Format::Azw3, read_azw3),
    ] {
        let sandbox = Sandbox::new();
        sandbox.select("paperwhite-2018");
        let source = sandbox.cbz("reticula.cbz", &[("1.png", data.clone())]);

        let book = read(&book(&sandbox.convert_to(&source, format)));

        let page = image::load_from_memory(&book.pages[0]).unwrap();
        assert_eq!((page.width(), page.height()), (1072, 1448), "{format:?}");
        assert!(book.pages[0].len() <= 128 * 1024, "{format:?}");
    }
}

#[test]
fn an_image_over_the_reader_limit_keeps_its_original_in_the_file() {
    // Ruído passa dos 128 KB por imagem da biblioteca: ela vai reduzida para a
    // leitura, e o original, à parte.
    let mut state = 1u32;
    let noise = image::GrayImage::from_fn(1072, 1448, |_, _| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        image::Luma([(state >> 24) as u8])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    noise.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    let data = data.into_inner();
    assert!(data.len() > 128 * 1024);

    for format in [Format::Mobi, Format::Azw3] {
        let sandbox = Sandbox::new();
        sandbox.select("original");
        let source = sandbox.cbz("ruido.cbz", &[("1.jpg", data.clone())]);

        let file = book(&sandbox.convert_to(&source, format));
        let written = std::fs::read(file).unwrap();

        // O cabeçalho do JPEG pode ser reescrito; o resto entra intacto.
        let tail = &data[data.len() - 64 * 1024..];
        assert!(written.windows(tail.len()).any(|w| w == tail), "{format:?}");
    }
}

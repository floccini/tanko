//! Junção: várias Fontes em um Livro, cada uma um Capítulo.

mod support;

use std::{fs, path::Path};

use support::{
    Book, Sandbox, add, convert_queue, jpeg, read_azw3, read_epub, read_mobi, run, without_density,
};
use tanko_core::{BookId, Command, Core, CoverChoice, Details, Error, Event, Format, Info};

type Read = fn(&Path) -> Book;

const FORMATS: [(Format, Read, &str); 3] = [
    (Format::Mobi, read_mobi, "mobi"),
    (Format::Azw3, read_azw3, "azw3"),
    (Format::Epub, read_epub, "epub"),
];

/// Põe cada Fonte na Fila, em um gesto próprio.
fn queue(core: &Core, sources: &[&Path]) {
    for source in sources {
        add(core, &[source]);
    }
}

fn join(core: &Core, ids: &[BookId]) -> (BookId, Vec<BookId>, Info) {
    match run(core, Command::Join { ids: ids.to_vec() }).as_slice() {
        [
            Event::Joined {
                id, replaces, info, ..
            },
        ] => (*id, replaces.clone(), info.clone()),
        other => panic!("sem Junção: {other:?}"),
    }
}

fn part_names(info: &Info) -> Vec<&str> {
    info.parts.iter().map(|part| part.name.as_str()).collect()
}

/// Converte a Fila e devolve o único Livro pronto.
fn converted(core: &Core, format: Format, read: Read) -> Book {
    let events = run(core, Command::ConvertQueue { format });
    let books: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Completed { book, .. } => Some(read(book)),
            _ => None,
        })
        .collect();
    assert_eq!(books.len(), 1, "{events:?}");
    books.into_iter().next().unwrap()
}

/// As Páginas ou a Capa sem o que o conversor reescreve no cabeçalho.
fn plain(images: &[Vec<u8>]) -> Vec<Vec<u8>> {
    images.iter().map(|i| without_density(i)).collect()
}

fn pages(shades: &[u8]) -> Vec<Vec<u8>> {
    shades.iter().map(|&s| without_density(&jpeg(s))).collect()
}

fn chapters(of: &[(&str, usize)]) -> Vec<(String, usize)> {
    of.iter()
        .map(|(name, page)| (name.to_string(), *page))
        .collect()
}

/// Três capítulos avulsos, com um tom em cada Página.
fn loose_chapters(sandbox: &Sandbox) -> [std::path::PathBuf; 3] {
    [
        (
            "Akira - Capítulo 1.cbz",
            vec![("1.jpg", jpeg(10)), ("2.jpg", jpeg(30))],
        ),
        ("Akira - Capítulo 2.cbz", vec![("1.jpg", jpeg(50))]),
        ("Akira - Capítulo 10.cbz", vec![("1.jpg", jpeg(70))]),
    ]
    .map(|(name, entries)| sandbox.cbz(name, &entries))
}

#[test]
fn nothing_is_joined_without_being_asked() {
    let sandbox = Sandbox::original();
    let [a, b, _] = loose_chapters(&sandbox);
    let core = sandbox.core();
    add(&core, &[&a, &b]);

    assert_eq!(run(&core, Command::Join { ids: vec![] }), []);
    assert_eq!(run(&core, Command::Join { ids: vec![1] }), []);
    assert_eq!(
        run(
            &core,
            Command::Join {
                ids: vec![1, 1, 99]
            }
        ),
        []
    );
    convert_queue(&core);
    assert_eq!(Sandbox::files_in(&sandbox.books()).len(), 2);
}

#[test]
fn each_joined_source_is_a_chapter_in_natural_order() {
    for (format, read, extension) in FORMATS {
        let sandbox = Sandbox::original();
        let [one, two, ten] = loose_chapters(&sandbox);
        let core = sandbox.core();
        // Fora de ordem na Fila.
        queue(&core, &[&ten, &one, &two]);

        let (id, replaces, info) = join(&core, &[1, 2, 3]);

        assert_eq!((id, replaces), (4, vec![2, 3, 1]));
        assert_eq!(info.name, "Akira");
        let names = [
            "Akira - Capítulo 1",
            "Akira - Capítulo 2",
            "Akira - Capítulo 10",
        ];
        assert_eq!(part_names(&info), names);
        let book = converted(&core, format, read);
        assert_eq!(book.title, "Akira");
        assert_eq!(plain(&book.pages), pages(&[10, 30, 50, 70]));
        assert_eq!(without_density(&book.cover), pages(&[10])[0]);
        assert_eq!(
            book.chapters,
            chapters(&[(names[0], 0), (names[1], 2), (names[2], 3)])
        );
        assert_eq!(
            Sandbox::files_in(&sandbox.books()),
            [format!("Akira.{extension}")]
        );
    }
}

#[test]
fn the_order_can_be_changed() {
    let sandbox = Sandbox::original();
    let [one, two, ten] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two, &ten]);
    let (id, ..) = join(&core, &[1, 2, 3]);

    let events = run(
        &core,
        Command::Reorder {
            id,
            parts: vec![3, 1, 2],
        },
    );
    let [Event::Edited { info, .. }] = events.as_slice() else {
        panic!("sem edição: {events:?}");
    };
    assert_eq!(
        info.parts.iter().map(|p| p.id).collect::<Vec<_>>(),
        [3, 1, 2]
    );
    // Uma ordem incompleta ou repetida não muda nada.
    run(
        &core,
        Command::Reorder {
            id,
            parts: vec![1, 2],
        },
    );
    run(
        &core,
        Command::Reorder {
            id,
            parts: vec![1, 1, 2],
        },
    );

    let book = converted(&core, Format::Mobi, read_mobi);
    assert_eq!(plain(&book.pages), pages(&[70, 10, 30, 50]));
    assert_eq!(without_density(&book.cover), pages(&[70])[0]);
    assert_eq!(
        book.chapters,
        chapters(&[
            ("Akira - Capítulo 10", 0),
            ("Akira - Capítulo 1", 1),
            ("Akira - Capítulo 2", 3),
        ])
    );
}

/// O nome sugerido para a Junção de Fontes com estes nomes.
fn suggested(names: &[&str]) -> String {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    for name in names {
        let source = sandbox.cbz(&format!("{name}.cbz"), &[("1.jpg", jpeg(10))]);
        add(&core, &[&source]);
    }
    let ids: Vec<BookId> = (1..=names.len() as u64).collect();
    join(&core, &ids).2.name
}

#[test]
fn the_title_is_suggested_from_what_the_names_have_in_common() {
    let cases: [(&[&str], &str); 7] = [
        (
            &[
                "Shangri-La Frontier - Capítulo 291",
                "Shangri-La Frontier - Capítulo 292",
            ],
            "Shangri-La Frontier",
        ),
        (&["Berserk c001", "Berserk c002"], "Berserk"),
        (
            &[
                "[Grupo] 20th Century Boys 01 (Digital)",
                "20th Century Boys 02",
            ],
            "20th Century Boys",
        ),
        (&["Dr. Stone Cap. 10", "Dr. Stone Cap. 11"], "Dr. Stone"),
        // Volumes da mesma série: a série, sem repetir o volume de um deles.
        (&["One Piece v01", "One Piece v02"], "One Piece"),
        (&["Monster v03 - Um", "Monster v03 - Dois"], "Monster v03"),
        // Nada em comum: o primeiro nome.
        (&["Naruto", "Bleach"], "Bleach"),
    ];
    for (names, expected) in cases {
        assert_eq!(suggested(names), expected, "{names:?}");
    }
}

#[test]
fn the_suggested_title_can_be_edited() {
    let sandbox = Sandbox::original();
    let [one, two, _] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two]);
    let (id, ..) = join(&core, &[1, 2]);
    let edit = |title: &str| Command::Edit {
        id,
        details: Details {
            title: title.into(),
            ..Details::default()
        },
    };

    run(&core, edit("Outro"));
    // Vazio volta à sugestão.
    let events = run(&core, edit(" "));
    assert!(matches!(&events[..], [Event::Edited { info, .. }] if info.name == "Akira"));
    run(&core, edit("Akira - Começo"));

    assert_eq!(
        converted(&core, Format::Epub, read_epub).title,
        "Akira - Começo"
    );
}

#[test]
fn undoing_brings_the_books_back_as_they_were() {
    let sandbox = Sandbox::original();
    let [one, two, ten] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two, &ten]);
    run(
        &core,
        Command::Edit {
            id: 2,
            details: Details {
                title: "O meio".into(),
                ..Details::default()
            },
        },
    );
    let (id, ..) = join(&core, &[1, 2]);

    let events = run(&core, Command::Unjoin { id });

    let [Event::Unjoined { id: gone, books }] = events.as_slice() else {
        panic!("não desfez: {events:?}");
    };
    assert_eq!(*gone, id);
    let back: Vec<_> = books.iter().map(|b| (b.id, b.info.name.as_str())).collect();
    assert_eq!(back, [(1, "Akira - Capítulo 1"), (2, "O meio")]);
    convert_queue(&core);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        [
            "Akira - Capítulo 1.mobi",
            "Akira - Capítulo 10.mobi",
            "O meio.mobi"
        ]
    );
}

#[test]
fn a_finished_book_is_neither_joined_nor_undone() {
    let sandbox = Sandbox::original();
    let [one, two, ten] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two]);
    let (id, ..) = join(&core, &[1, 2]);
    convert_queue(&core);
    add(&core, &[&ten]);

    assert_eq!(run(&core, Command::Unjoin { id }), []);
    assert_eq!(run(&core, Command::Join { ids: vec![id, 4] }), []);
}

#[test]
fn joining_a_junction_adds_to_it_and_undoing_separates_everything() {
    let sandbox = Sandbox::original();
    let [one, two, ten] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two, &ten]);
    let (first, ..) = join(&core, &[1, 2]);
    // A ordem dada à primeira Junção não se perde.
    run(
        &core,
        Command::Reorder {
            id: first,
            parts: vec![2, 1],
        },
    );

    let (id, _, info) = join(&core, &[first, 3]);

    assert_eq!(
        info.parts.iter().map(|p| p.id).collect::<Vec<_>>(),
        [2, 1, 3]
    );
    let events = run(&core, Command::Unjoin { id });
    assert!(matches!(&events[..], [Event::Unjoined { books, .. }] if books.len() == 3));
}

#[test]
fn subfolders_become_chapters_under_their_source_and_no_page_is_lost() {
    for (format, read, _) in FORMATS {
        let sandbox = Sandbox::original();
        // Imagens na raiz e em subpastas.
        let mixed = sandbox.cbz(
            "v1.cbz",
            &[
                ("capa.jpg", jpeg(10)),
                ("extra/1.jpg", jpeg(30)),
                ("extra/bonus/1.jpg", jpeg(50)),
            ],
        );
        // Uma pasta que embrulha tudo não é um Capítulo.
        let wrapped = sandbox.cbz("v2.cbz", &[("v2/1.jpg", jpeg(70))]);
        // Só subpastas, com os mesmos nomes das do primeiro.
        let folders = sandbox.cbz(
            "v3.cbz",
            &[("extra/1.jpg", jpeg(90)), ("outra/1.jpg", jpeg(110))],
        );
        let core = sandbox.core();
        queue(&core, &[&mixed, &wrapped, &folders]);
        join(&core, &[1, 2, 3]);

        let book = converted(&core, format, read);

        assert_eq!(plain(&book.pages), pages(&[10, 30, 50, 70, 90, 110]));
        assert_eq!(
            book.chapters,
            chapters(&[
                ("v1", 0),
                ("v1 / extra", 1),
                ("v1 / extra / bonus", 2),
                ("v2", 3),
                ("v3 / extra", 4),
                ("v3 / outra", 5),
            ])
        );
    }
}

#[test]
fn sources_with_the_same_name_keep_one_chapter_each() {
    let sandbox = Sandbox::original();
    let a = sandbox.file("a/Extra/1.jpg", &jpeg(10));
    let b = sandbox.file("b/Extra/1.jpg", &jpeg(30));
    let core = sandbox.core();
    queue(&core, &[a.parent().unwrap(), b.parent().unwrap()]);
    join(&core, &[1, 2]);

    let book = converted(&core, Format::Mobi, read_mobi);

    assert_eq!(book.chapters, chapters(&[("Extra", 0), ("Extra", 1)]));
}

#[test]
fn a_chosen_cover_follows_its_image() {
    let sandbox = Sandbox::original();
    let [one, two, _] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two]);
    run(
        &core,
        Command::SetCover {
            id: 1,
            cover: CoverChoice::Page {
                image: "2.jpg".into(),
            },
        },
    );
    let (id, _, info) = join(&core, &[1, 2]);
    let events = run(&core, Command::ListImages { id });
    let [Event::Images { images, .. }] = events.as_slice() else {
        panic!("sem imagens: {events:?}");
    };
    assert_eq!(images.len(), 3);
    assert_eq!(info.cover.as_ref(), Some(&images[1].key));
    assert_eq!(images[2].name, "Akira - Capítulo 2/1.jpg");

    run(
        &core,
        Command::Reorder {
            id,
            parts: vec![2, 1],
        },
    );

    let book = converted(&core, Format::Mobi, read_mobi);
    assert_eq!(without_density(&book.cover), pages(&[30])[0]);
}

#[test]
fn a_corrupt_image_is_named_with_its_source() {
    let sandbox = Sandbox::original();
    let [one, ..] = loose_chapters(&sandbox);
    let broken = sandbox.cbz(
        "Akira - Capítulo 2.cbz",
        &[("1.jpg", jpeg(50)), ("2.jpg", b"estragada".to_vec())],
    );
    let core = sandbox.core();
    queue(&core, &[&one, &broken]);
    let (id, ..) = join(&core, &[1, 2]);

    let events = convert_queue(&core);

    let failed = Event::Failed {
        id,
        error: Error::CorruptImages {
            names: vec!["Akira - Capítulo 2/2.jpg".into()],
        },
    };
    assert!(events.contains(&failed), "{events:?}");
}

#[test]
fn the_junction_comes_back_and_can_be_undone_after_reopening() {
    let sandbox = Sandbox::original();
    let [one, two, _] = loose_chapters(&sandbox);
    let core = sandbox.core();
    queue(&core, &[&one, &two]);
    let (id, _, info) = join(&core, &[1, 2]);
    // Uma Fonte reunida já está na Fila.
    let again = add(&core, &[&two]);
    assert!(matches!(&again[..], [Event::Added { id: same, .. }] if *same == id));
    fs::remove_file(&two).unwrap();
    drop(core);

    let core = sandbox.core();
    let events = run(&core, Command::Restore);
    let missing = |id| Event::Failed {
        id,
        error: Error::SourceNotFound,
    };
    assert!(matches!(&events[0], Event::Added { info: restored, .. } if *restored == info));
    assert_eq!(events[1..], [missing(id)]);
    // Localizar uma Junção a trocaria por uma Fonte só: não vale.
    let locate = Command::Locate {
        id,
        sources: vec![one.clone()],
    };
    assert_eq!(run(&core, locate), []);

    let events = run(&core, Command::Unjoin { id });
    assert!(matches!(&events[0], Event::Unjoined { books, .. } if books.len() == 2));
    assert_eq!(events[1..], [missing(2)]);
}

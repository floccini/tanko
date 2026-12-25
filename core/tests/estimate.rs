//! A estimativa do tamanho do EPUB, feita antes da conversão.

mod support;

use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use image::{ImageFormat, Rgb, RgbImage};
use support::{Sandbox, add, jpeg, run};
use tanko_core::{BookId, Command, Core, Estimate, Event, Format, Web};

/// Uma imagem cheia de detalhe, que não encolhe como uma lisa.
fn noisy(seed: u32, width: u32, height: u32) -> Vec<u8> {
    let image = RgbImage::from_fn(width, height, |x, y| {
        let mixed = (x ^ (y << 11) ^ (seed << 22)).wrapping_mul(0x9e37_79b1);
        Rgb([(mixed >> 24) as u8; 3])
    });
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    data.into_inner()
}

/// Uma pasta com `count` imagens JPEG de `megabytes` cada, todas o mesmo
/// arquivo no disco.
fn heavy_folder(sandbox: &Sandbox, count: usize, megabytes: usize) -> PathBuf {
    let mut data = jpeg(100);
    // O que sobra depois do fim do JPEG vai junto no Perfil Original.
    data.resize(megabytes * 1_000_000, 0);
    let first = sandbox.file("pesado/000.jpg", &data);
    let folder = first.parent().unwrap().to_path_buf();
    for page in 1..count {
        std::fs::hard_link(&first, folder.join(format!("{page:03}.jpg"))).unwrap();
    }
    folder
}

fn added(core: &Core, source: &Path) -> BookId {
    match add(core, &[source]).as_slice() {
        [Event::Added { id, .. }] => *id,
        other => panic!("esperava o Livro na Fila, veio {other:?}"),
    }
}

fn ask(core: &Core, id: BookId) -> Option<Estimate> {
    match run(core, Command::EstimateEpub { id }).as_slice() {
        [Event::EpubEstimate { estimate, .. }] => *estimate,
        other => panic!("esperava a estimativa, veio {other:?}"),
    }
}

/// Põe a Fonte na Fila e pede a estimativa.
fn estimate(sandbox: &Sandbox, source: &Path) -> Option<Estimate> {
    let core = sandbox.core();
    let id = added(&core, source);
    ask(&core, id)
}

#[test]
fn the_estimate_is_close_to_the_size_of_the_epub_that_comes_out() {
    let sandbox = Sandbox::new();
    sandbox.select("paperwhite-2018");
    // Mais imagens que a amostra, com tamanhos diferentes e uma Página dupla.
    let mut images: Vec<(String, Vec<u8>)> = (0..30)
        .map(|i| (format!("{i:02}.jpg"), noisy(i, 300 + 20 * (i % 7), 500)))
        .collect();
    images.push(("30.jpg".into(), noisy(30, 800, 500)));
    let entries: Vec<(&str, Vec<u8>)> = images
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    let source = sandbox.cbz("volume.cbz", &entries);

    let estimated = estimate(&sandbox, &source).unwrap();

    assert!(Sandbox::files_in(&sandbox.books()).is_empty());
    let book = match sandbox.convert_to(&source, Format::Epub).pop() {
        Some(Event::Completed { book, .. }) => book,
        other => panic!("esperava um Livro, veio {other:?}"),
    };
    let real = std::fs::metadata(book).unwrap().len();
    assert!(
        estimated.bytes.abs_diff(real) < real / 10,
        "estimou {} e saíram {real}",
        estimated.bytes
    );
    assert_eq!((estimated.parts, estimated.unsure), (1, false));
}

#[test]
fn a_book_over_the_send_to_kindle_limit_announces_its_parts() {
    // Quantas Partes, e se o número é incerto por estar perto do limite.
    for (count, expected) in [(30, (1, false)), (38, (2, true)), (42, (2, false))] {
        let sandbox = Sandbox::original();
        let source = heavy_folder(&sandbox, count, 5);

        let estimated = estimate(&sandbox, &source).unwrap();

        assert_eq!(
            (estimated.parts, estimated.unsure),
            expected,
            "{}",
            estimated.bytes
        );
    }
}

#[test]
fn an_unreadable_source_has_no_estimate() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("ruim.cbz", &[("1.jpg", b"nada".to_vec())]);

    assert_eq!(estimate(&sandbox, &source), None);
}

#[test]
fn an_estimate_already_made_is_answered_without_reading_the_source_again() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("volume.cbz", &[("1.jpg", noisy(1, 300, 500))]);
    let core = sandbox.core();
    let id = added(&core, &source);
    let first = ask(&core, id).unwrap();
    // Outro conteúdo com a mesma data: só quem relê a Fonte perceberia.
    let modified = std::fs::metadata(&source).unwrap().modified().unwrap();
    std::fs::write(&source, b"nada").unwrap();
    let file = std::fs::File::options().write(true).open(&source).unwrap();
    file.set_modified(modified).unwrap();

    assert_eq!(ask(&core, id), Some(first));

    // Outro Perfil pede outra conta, e esta já não consegue ler.
    run(
        &core,
        Command::SelectProfile {
            id: "scribe".into(),
        },
    );
    assert_eq!(ask(&core, id), None);
    run(
        &core,
        Command::SelectProfile {
            id: "paperwhite-2026".into(),
        },
    );
    assert_eq!(ask(&core, id), Some(first));

    // Um arquivo trocado, com data nova, é lido de novo.
    file.set_modified(modified + Duration::from_secs(60))
        .unwrap();
    assert_eq!(ask(&core, id), None);
}

/// Uma internet que não responde enquanto o teste não soltar.
struct Stuck {
    asked: Sender<()>,
    release: Mutex<Receiver<()>>,
}

impl Web for Stuck {
    fn post_json(&self, _url: &str, _body: &str) -> Result<String, String> {
        self.asked.send(()).unwrap();
        let _ = self
            .release
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(60));
        Err("sem resposta".into())
    }

    fn get(&self, _url: &str) -> Result<Vec<u8>, String> {
        Err("sem resposta".into())
    }
}

#[test]
fn the_estimate_does_not_wait_for_the_online_search() {
    let sandbox = Sandbox::new();
    let (asked, was_asked) = channel();
    let (release, released) = channel();
    let core = sandbox.core().with_web(Stuck {
        asked,
        release: Mutex::new(released),
    });
    let source = sandbox.cbz("Obra v01.cbz", &[("1.jpg", jpeg(100))]);

    std::thread::scope(|scope| {
        let (added, was_added) = channel();
        let core = &core;
        let search = scope.spawn(move || {
            core.execute(
                Command::Add {
                    sources: vec![source],
                    join: false,
                },
                |event| {
                    if let Event::Added { id, .. } = event {
                        added.send(id).unwrap();
                    }
                },
            );
        });
        let id = was_added.recv().unwrap();
        was_asked.recv().unwrap();

        assert!(ask(core, id).is_some());

        assert!(!search.is_finished());
        release.send(()).unwrap();
    });
}

#[test]
fn many_books_asked_at_once_are_all_estimated() {
    let sandbox = Sandbox::new();
    let core = sandbox.core().with_parallel_books(3);
    let ids: Vec<BookId> = (0..18)
        .map(|i| {
            let image = noisy(i, 300, 400 + 10 * i);
            added(
                &core,
                &sandbox.cbz(&format!("{i:02}.cbz"), &[("1.jpg", image)]),
            )
        })
        .collect();

    let together: Vec<Option<Estimate>> = std::thread::scope(|scope| {
        let core = &core;
        let asked: Vec<_> = ids
            .iter()
            .map(|&id| scope.spawn(move || ask(core, id)))
            .collect();
        asked.into_iter().map(|one| one.join().unwrap()).collect()
    });

    assert!(together.iter().all(Option::is_some));
}

//! A Capa achada na internet e a escolhida pelo usuário, com um serviço de
//! mentira no lugar do AniList e do MangaDex.

mod support;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

use image::ImageFormat;
use serde_json::{Value, json};
use support::{Sandbox, add, convert_queue, image, jpeg, read_epub, run};
use tanko_core::{Command, Core, CoverChoice, Details, Event, Format, Info, Web};

/// A obra "Obra Longa", com a capa japonesa de cada volume em um tom.
#[derive(Clone, Default)]
struct Service {
    /// Os endereços pedidos ao MangaDex.
    got: Arc<Mutex<Vec<String>>>,
    /// Segura o download até alguém avisar.
    gate: Option<Arc<Mutex<mpsc::Receiver<()>>>>,
    /// O MangaDex aponta para outra obra do AniList.
    stranger: bool,
    offline: bool,
    /// A obra tem uma capa só, sem número de volume.
    one_shot: bool,
    /// O MangaDex só acha a obra pelo título em inglês.
    english_only: bool,
}

/// Os tons das capas dos volumes 1 e 2.
const WEB: [u8; 2] = [150, 220];

impl Web for Service {
    fn post_json(&self, _url: &str, _body: &str) -> Result<String, String> {
        let media = json!([{
            "id": 7, "popularity": 10,
            "title": { "romaji": "Obra Longa", "english": "Long Work" }, "synonyms": [],
            "staff": { "edges": [{ "role": "Story", "node": { "name": { "full": "Autora" } } }] },
        }]);
        Ok(json!({ "data": { "Page": { "media": media } } }).to_string())
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        self.got.lock().unwrap().push(url.to_string());
        if self.offline {
            return Err("sem internet".into());
        }
        let answer = |data: Value| Ok(json!({ "data": data, "total": 4 }).to_string().into_bytes());
        if url.starts_with("https://api.mangadex.org/manga?") {
            if self.english_only && !url.ends_with("title=Long%20Work") {
                return answer(json!([]));
            }
            let al = if self.stranger { "8" } else { "7" };
            return answer(json!([{ "id": "obra", "attributes": { "links": { "al": al } } }]));
        }
        if url.starts_with("https://api.mangadex.org/cover?") {
            let cover = |volume: &str, locale: &str, file: &str| json!({ "attributes": { "volume": volume, "locale": locale, "fileName": file } });
            if self.one_shot {
                let single = json!({ "volume": null, "locale": "ja", "fileName": "1.jpg" });
                return answer(json!([{ "attributes": single }]));
            }
            return answer(json!([
                cover("1", "en", "ingles.jpg"),
                cover("1", "ja", "1.jpg"),
                cover("1.1", "ja", "variante.jpg"),
                cover("2", "ja", "2.jpg"),
            ]));
        }
        if let Some(gate) = &self.gate {
            gate.lock().unwrap().recv().unwrap();
        }
        match url {
            "https://uploads.mangadex.org/covers/obra/1.jpg" => Ok(jpeg(WEB[0])),
            "https://uploads.mangadex.org/covers/obra/2.jpg" => Ok(jpeg(WEB[1])),
            _ => Err(format!("capa errada: {url}")),
        }
    }
}

fn source(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(40)), ("2.jpg", jpeg(90))])
}

fn core(sandbox: &Sandbox, service: &Service) -> Core {
    sandbox.core().with_web(service.clone())
}

/// Os dados mais recentes entre os eventos.
fn latest(events: &[Event]) -> Info {
    let found = events.iter().rev().find_map(|event| match event {
        Event::Added { info, .. } | Event::Edited { info, .. } | Event::Joined { info, .. } => {
            Some(info.clone())
        }
        _ => None,
    });
    found.expect("sem dados do Livro")
}

/// O tom do meio da Capa do Livro convertido, em EPUB.
fn cover_of(sandbox: &Sandbox, core: &Core, name: &str) -> u8 {
    let format = Format::Epub;
    run(core, Command::ConvertQueue { format });
    tone(&read_epub(&sandbox.books().join(format!("{name}.epub"))).cover)
}

fn tone(jpeg: &[u8]) -> u8 {
    let image = image::load_from_memory(jpeg).unwrap().to_luma8();
    image.get_pixel(image.width() / 2, image.height() / 2)[0]
}

fn assert_tone(found: u8, expected: u8) {
    assert!(found.abs_diff(expected) <= 4, "tom {found}, não {expected}");
}

fn set(core: &Core, id: u64, cover: CoverChoice) -> Vec<Event> {
    run(core, Command::SetCover { id, cover })
}

fn page(image: &str) -> CoverChoice {
    CoverChoice::Page {
        image: image.into(),
    }
}

#[test]
fn the_cover_of_the_volume_comes_from_the_internet() {
    // Sem volume, vale o primeiro.
    for (name, expected) in [
        ("Obra Longa v02", WEB[1]),
        ("Obra Longa - Capítulo 5", WEB[0]),
        // Vários volumes em um arquivo, com o site no nome.
        ("Site.info_Obra Longa vol 01-06", WEB[0]),
    ] {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, &format!("{name}.cbz"));
        let core = core(&sandbox, &Service::default());

        let events = add(&core, &[&chapter]);

        assert!(matches!(events[0], Event::Added { .. }));
        assert!(latest(&events).web_cover.is_some());
        let title = latest(&events).name;
        assert_tone(cover_of(&sandbox, &core, &title), expected);
    }
}

#[test]
fn the_cover_is_found_by_another_title_of_the_work() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa v02.cbz");
    let service = Service {
        english_only: true,
        ..Service::default()
    };

    let events = add(&core(&sandbox, &service), &[&chapter]);

    assert!(latest(&events).web_cover.is_some());
}

/// O que se avisa sobre a busca do Livro 1: `true` no começo, `false` no fim, e
/// `None` quando a Capa da internet chega.
fn search_of(events: &[Event]) -> Vec<Option<bool>> {
    let steps = events.iter().filter_map(|event| match event {
        Event::CoverSearch { id: 1, active } => Some(Some(*active)),
        Event::Edited { id: 1, info } if info.web_cover.is_some() => Some(None),
        _ => None,
    });
    let mut steps: Vec<_> = steps.collect();
    // O autor chega em outro aviso, já com a Capa ou sem ela.
    steps.dedup();
    steps
}

#[test]
fn the_search_is_announced_until_the_cover_is_there_or_given_up() {
    let cases = [
        (Service::default(), vec![Some(true), None, Some(false)]),
        (
            Service {
                offline: true,
                ..Service::default()
            },
            vec![Some(true), Some(false)],
        ),
        (
            Service {
                stranger: true,
                ..Service::default()
            },
            vec![Some(true), Some(false)],
        ),
    ];
    for (service, expected) in cases {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, "Obra Longa.cbz");

        let events = add(&core(&sandbox, &service), &[&chapter]);

        assert_eq!(search_of(&events), expected);
    }
}

#[test]
fn the_user_picks_a_page_a_file_or_goes_back_to_the_internet_one() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    // Deitada: a imagem do usuário não é cortada ao meio.
    let own = sandbox.file("minha.png", &image(200, 120, 80, ImageFormat::Png));
    let service = Service::default();
    add(&core(&sandbox, &service), &[&chapter]);

    let cases = [
        (page("2.jpg"), 90),
        // A primeira página também é uma escolha.
        (page("1.jpg"), 40),
        (CoverChoice::File { path: own.clone() }, 200),
        (CoverChoice::Automatic, WEB[0]),
    ];
    for (choice, expected) in cases {
        let core = core(&sandbox, &service);
        run(&core, Command::Restore);
        set(&core, 1, choice);
        let thumbnail = run(&core, Command::Thumbnail { id: 1, cover: None });
        let [Event::Thumbnail { jpeg, .. }] = &thumbnail[..] else {
            panic!("sem miniatura: {thumbnail:?}");
        };
        use base64::{Engine, engine::general_purpose::STANDARD};
        assert_tone(tone(&STANDARD.decode(jpeg).unwrap()), expected);
    }
}

#[test]
fn the_chosen_file_is_copied_and_reaches_the_book_after_reopening() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    let own = sandbox.file("minha.png", &image(200, 120, 80, ImageFormat::Png));
    let first = sandbox.core();
    add(&first, &[&chapter]);
    set(&first, 1, CoverChoice::File { path: own.clone() });
    std::fs::remove_file(&own).unwrap();

    let reopened = sandbox.core();
    run(&reopened, Command::Restore);

    assert_tone(cover_of(&sandbox, &reopened, "Obra Longa"), 200);
    let cover = read_epub(&sandbox.books().join("Obra Longa.epub")).cover;
    let cover = image::load_from_memory(&cover).unwrap();
    assert!(cover.width() > cover.height(), "a imagem foi cortada");
}

#[test]
fn a_file_that_is_not_an_image_is_refused() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    let text = sandbox.file("nota.png", b"isto nao e uma imagem");
    let core = sandbox.core();
    add(&core, &[&chapter]);

    let events = set(&core, 1, CoverChoice::File { path: text });

    assert!(matches!(events[..], [Event::Rejected { .. }]), "{events:?}");
    assert_tone(cover_of(&sandbox, &core, "Obra Longa"), 40);
}

#[test]
fn without_certainty_or_network_the_first_image_is_the_cover() {
    let services = [
        Service {
            stranger: true,
            ..Service::default()
        },
        Service {
            offline: true,
            ..Service::default()
        },
    ];
    let volumes = services.map(|service| (service, "Obra Longa"));
    // Um volume que o MangaDex não tem.
    let missing = (Service::default(), "Obra Longa v09");
    for (service, name) in volumes.into_iter().chain([missing]) {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, &format!("{name}.cbz"));
        let core = core(&sandbox, &service);

        let events = add(&core, &[&chapter]);

        assert_eq!(latest(&events).web_cover, None, "{name}");
        let title = latest(&events).name;
        assert_tone(cover_of(&sandbox, &core, &title), 40);
    }
}

#[test]
fn a_one_shot_has_its_only_cover_without_a_volume_number() {
    for (name, found) in [("Obra Longa", true), ("Obra Longa v02", false)] {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, &format!("{name}.cbz"));
        let service = Service {
            one_shot: true,
            ..Service::default()
        };

        let events = add(&core(&sandbox, &service), &[&chapter]);

        assert_eq!(latest(&events).web_cover.is_some(), found, "{name}");
    }
}

#[test]
fn nothing_is_downloaded_when_the_search_is_off() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    run(&sandbox.core(), Command::SetAuthorSearch { enabled: false });
    let service = Service::default();

    add(&core(&sandbox, &service), &[&chapter]);

    assert!(service.got.lock().unwrap().is_empty());
}

#[test]
fn another_volume_is_searched_again_but_the_choice_stays() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    let core = core(&sandbox, &Service::default());
    add(&core, &[&chapter]);
    set(&core, 1, page("2.jpg"));

    let events = run(
        &core,
        Command::Edit {
            id: 1,
            details: Details {
                title: "Obra Longa".into(),
                series: "Obra Longa".into(),
                volume: Some(2),
                author: String::new(),
            },
        },
    );

    assert!(latest(&events).web_cover.is_some());
    assert_eq!(latest(&events).cover.as_deref(), Some("2.jpg"));
    set(&core, 1, CoverChoice::Automatic);
    let title = "Obra Longa v02";
    assert_tone(cover_of(&sandbox, &core, title), WEB[1]);
}

#[test]
fn the_copies_leave_with_their_books() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    let core = core(&sandbox, &Service::default());
    add(&core, &[&chapter]);
    let copies = sandbox.data().join("capas");
    assert_eq!(Sandbox::files_in(&copies).len(), 1);

    run(&core, Command::Remove { id: 1 });

    assert_eq!(Sandbox::files_in(&copies), Vec::<String>::new());
}

#[test]
fn a_joined_book_gets_the_cover_and_unjoining_keeps_the_choices() {
    let sandbox = Sandbox::new();
    let one = source(&sandbox, "Obra Longa - Capítulo 1.cbz");
    let two = source(&sandbox, "Obra Longa - Capítulo 2.cbz");
    let own = sandbox.file("minha.png", &image(200, 120, 80, ImageFormat::Png));
    let core = core(&sandbox, &Service::default());
    add(&core, &[&one, &two]);
    set(&core, 2, CoverChoice::File { path: own });

    let joined = latest(&run(&core, Command::Join { ids: vec![1, 2] }));
    assert!(joined.web_cover.is_some());
    assert_eq!(joined.own_cover, None);

    let events = run(&core, Command::Unjoin { id: 3 });
    let [Event::Unjoined { books, .. }] = &events[..] else {
        panic!("não desfez: {events:?}");
    };
    assert!(books[1].info.own_cover.is_some());
    assert!(books[0].info.web_cover.is_some());
}

#[test]
fn a_conversion_waits_for_the_cover_that_is_on_the_way() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa.cbz");
    let (release, gate) = mpsc::channel();
    let service = Service {
        gate: Some(Arc::new(Mutex::new(gate))),
        ..Service::default()
    };
    let core = core(&sandbox, &service);
    let asked = || {
        let got = service.got.lock().unwrap();
        got.iter().any(|url| url.contains("uploads."))
    };

    thread::scope(|scope| {
        scope.spawn(|| add(&core, &[&chapter]));
        while !asked() {
            thread::sleep(Duration::from_millis(5));
        }
        let conversion = scope.spawn(|| convert_queue(&core));
        thread::sleep(Duration::from_millis(100));
        assert!(!conversion.is_finished(), "converteu sem esperar a Capa");
        release.send(()).unwrap();
    });

    let book = support::read_mobi(&sandbox.books().join("Obra Longa.mobi"));
    assert_tone(tone(&book.cover), WEB[0]);
}

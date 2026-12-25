//! A busca do autor na internet, com um serviço de mentira no lugar do AniList.

mod support;

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use serde_json::{Value, json};
use support::{Sandbox, add, jpeg, read_epub, run};
use tanko_core::{Command, Core, Details, Event, Format, Web};

/// Responde sempre o mesmo e guarda o que foi perguntado.
#[derive(Clone)]
struct Service {
    answer: Result<String, String>,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Service {
    fn answering(media: &[Value]) -> Self {
        Self::raw(Ok(
            json!({ "data": { "Page": { "media": media } } }).to_string()
        ))
    }

    fn raw(answer: Result<String, String>) -> Self {
        Self {
            answer,
            asked: Arc::default(),
        }
    }

    /// Os nomes perguntados, na ordem.
    fn asked(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked
            .iter()
            .map(|body| {
                let body: Value = serde_json::from_str(body).unwrap();
                body["variables"]["search"].as_str().unwrap().to_string()
            })
            .collect()
    }
}

impl Web for Service {
    fn post_json(&self, _url: &str, body: &str) -> Result<String, String> {
        self.asked.lock().unwrap().push(body.to_string());
        self.answer.clone()
    }

    fn get(&self, _url: &str) -> Result<Vec<u8>, String> {
        Err("sem capas".into())
    }
}

fn work(title: &str, popularity: u32, staff: &[(&str, &str)]) -> Value {
    let edges: Vec<Value> = staff
        .iter()
        .map(|(role, name)| json!({ "role": role, "node": { "name": { "full": name } } }))
        .collect();
    json!({ "popularity": popularity, "title": { "romaji": title, "english": null }, "synonyms": [], "staff": { "edges": edges } })
}

fn obra() -> Value {
    work(
        "Obra Longa",
        1000,
        &[("Art", "Desenho"), ("Story (vol 1-3)", "Autora")],
    )
}

fn source(sandbox: &Sandbox, name: &str) -> std::path::PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(10))])
}

/// Os autores que a Fila mostra depois de adicionar as Fontes.
fn authors(core: &Core, sources: &[&Path]) -> Vec<String> {
    let mut authors = Vec::new();
    for event in add(core, sources) {
        match event {
            Event::Added { info, .. } => authors.push(info.details.author),
            Event::Edited { id, info } => authors[id as usize - 1] = info.details.author,
            Event::CoverSearch { .. } => {}
            other => panic!("evento inesperado: {other:?}"),
        }
    }
    authors
}

#[test]
fn chapters_of_one_series_ask_once_and_the_author_reaches_the_book() {
    let sandbox = Sandbox::new();
    let one = source(&sandbox, "Obra Longa - Capítulo 291 (RAW).cbz");
    let two = source(&sandbox, "Obra Longa 097.cbz");
    let service = Service::answering(&[obra()]);
    let core = sandbox.core().with_web(service.clone());

    assert_eq!(
        authors(&core, &[&one, &two]),
        ["Autora, Desenho", "Autora, Desenho"]
    );
    assert_eq!(service.asked(), ["Obra Longa"]);

    run(
        &core,
        Command::ConvertQueue {
            format: Format::Epub,
        },
    );
    let book = sandbox.books().join("Obra Longa - Capítulo 291 (RAW).epub");
    assert_eq!(read_epub(&book).author, "Autora, Desenho");
}

#[test]
fn a_doubtful_answer_is_not_used() {
    let cases = [
        // Nome parecido, mas não o mesmo.
        vec![work("Obra Longa Gaiden", 9, &[("Story", "Outra")])],
        // Duas obras com o mesmo nome, lidas em medida parecida.
        vec![
            obra(),
            work("obra  longa", 500, &[("Story & Art", "Outra")]),
        ],
        // Ninguém assina a história.
        vec![work("Obra Longa", 9, &[("Assistant", "Alguém")])],
        vec![],
    ];
    for media in cases {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, "Obra Longa v01.cbz");
        let core = sandbox.core().with_web(Service::answering(&media));

        assert_eq!(authors(&core, &[&chapter]), [""], "{media:?}");
    }
}

#[test]
fn the_well_known_work_wins_over_its_obscure_namesakes() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa v01.cbz");
    let mut nickname = work("Outra Coisa", 9000, &[("Story", "Apelido")]);
    nickname["synonyms"] = json!(["Obra Longa"]);
    let adapted = work(
        "Obra Longa",
        1000,
        &[("Story & Art", "Desenho"), ("Original Story", "Romancista")],
    );
    let obscure = work("Obra Longa", 50, &[("Story & Art", "Outra")]);
    let core = sandbox
        .core()
        .with_web(Service::answering(&[obscure, nickname, adapted]));

    assert_eq!(authors(&core, &[&chapter]), ["Romancista, Desenho"]);
}

#[test]
fn the_franchise_creator_counts_only_when_nobody_else_signs() {
    let cases = [
        (
            vec![("Original Creator", "Empresa"), ("Story & Art", "Mangaká")],
            "Mangaká",
        ),
        (vec![("Original Creator", "Empresa")], "Empresa"),
    ];
    for (staff, expected) in cases {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, "Obra Longa v01.cbz");
        let media = [work("Obra Longa", 9, &staff)];
        let core = sandbox.core().with_web(Service::answering(&media));

        assert_eq!(authors(&core, &[&chapter]), [expected]);
    }
}

#[test]
fn without_an_answer_the_book_is_converted_all_the_same() {
    for answer in [Err("sem internet".into()), Ok("<html>".into())] {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, "Obra Longa v01.cbz");
        let core = sandbox.core().with_web(Service::raw(answer));

        assert_eq!(authors(&core, &[&chapter]), [""]);
        let events = run(
            &core,
            Command::ConvertQueue {
                format: Format::Epub,
            },
        );
        assert!(matches!(events.last(), Some(Event::Completed { .. })));
    }
}

#[test]
fn the_first_failure_ends_the_search() {
    let sandbox = Sandbox::new();
    let one = source(&sandbox, "Uma v01.cbz");
    let two = source(&sandbox, "Outra v01.cbz");
    let service = Service::raw(Err("sem internet".into()));
    let core = sandbox.core().with_web(service.clone());

    authors(&core, &[&one, &two]);

    assert_eq!(service.asked().len(), 1);
}

#[test]
fn a_book_without_a_name_is_not_searched_and_the_work_found_names_the_author() {
    let sandbox = Sandbox::new();
    let tagged = source(&sandbox, "[Fulana] Obra Longa.cbz");
    let number = source(&sandbox, "001.cbz");
    let service = Service::answering(&[obra()]);
    let core = sandbox.core().with_web(service.clone());

    // O "[Fulana]" do nome é um palpite: vale o autor da obra reconhecida.
    assert_eq!(authors(&core, &[&number, &tagged]), ["", "Autora, Desenho"]);
    assert_eq!(service.asked(), ["Obra Longa"]);
}

#[test]
fn a_tag_in_the_name_stays_when_the_work_is_not_found() {
    let sandbox = Sandbox::new();
    let tagged = source(&sandbox, "[Fulana] Obra Longa.cbz");
    let core = sandbox.core().with_web(Service::answering(&[]));

    assert_eq!(authors(&core, &[&tagged]), ["Fulana"]);
}

#[test]
fn a_scan_group_is_not_the_author_and_does_not_hide_the_work() {
    for name in [
        "[TCB Scans] Obra Longa [One-Shot].cbz",
        "[MangaHere] Obra Longa 0-14.cbz",
        "Obra Longa (Digital) (1r0n).cbz",
    ] {
        let sandbox = Sandbox::new();
        let chapter = source(&sandbox, name);
        assert_eq!(authors(&sandbox.core(), &[&chapter]), [""], "{name}");

        let service = Service::answering(&[obra()]);
        let core = Sandbox::new().core().with_web(service.clone());

        assert_eq!(authors(&core, &[&chapter]), ["Autora, Desenho"], "{name}");
        assert_eq!(service.asked(), ["Obra Longa"], "{name}");
    }
}

#[test]
fn the_search_can_be_turned_off_and_stays_off() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa v01.cbz");
    run(&sandbox.core(), Command::SetAuthorSearch { enabled: false });
    let service = Service::answering(&[obra()]);
    let core = sandbox.core().with_web(service.clone());

    assert_eq!(authors(&core, &[&chapter]), [""]);
    assert_eq!(service.asked(), Vec::<String>::new());
}

#[test]
fn what_the_user_typed_is_not_replaced() {
    let sandbox = Sandbox::new();
    let chapter = source(&sandbox, "Obra Longa v01.cbz");
    let core = sandbox.core();
    authors(&core, &[&chapter]);
    run(
        &core,
        Command::Edit {
            id: 1,
            details: Details {
                title: "Meu".into(),
                ..Details::default()
            },
        },
    );
    let service = Service::answering(&[obra()]);
    let core = sandbox.core().with_web(service.clone());

    // O Livro já espera na Fila com o autor em branco, como o usuário deixou.
    assert_eq!(authors(&core, &[&chapter]), [""]);
}

#[test]
fn an_underscore_in_place_of_the_apostrophe_does_not_hide_the_work() {
    let sandbox = Sandbox::new();
    let jojo = source(&sandbox, "JoJo_s Adventure v10 (Digital).cbz");
    let spaced = source(&sandbox, "Don_t_Stop_v01.cbz");
    let gate = source(&sandbox, "Steins_Gate 0.cbz");
    let service = Service::answering(&[]);
    let core = sandbox.core().with_web(service.clone());

    let names: Vec<String> = add(&core, &[&jojo, &spaced, &gate])
        .into_iter()
        .filter_map(|event| match event {
            Event::Added { info, .. } => Some(info.name),
            _ => None,
        })
        .collect();

    assert_eq!(
        names,
        ["Don't Stop v01", "JoJo's Adventure v10", "Steins_Gate 0"]
    );
    assert_eq!(
        service.asked(),
        ["Don't Stop", "JoJo's Adventure", "Steins Gate 0"]
    );
}

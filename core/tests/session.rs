//! A Fila e os Concluídos entre uma sessão e outra. Reabrir o app é criar outro
//! núcleo sobre as mesmas pastas.

mod support;

use std::{fs, path::PathBuf};

use support::{Sandbox, add, convert_answering, convert_queue, info, jpeg, run};
use tanko_core::{Choice, Command, Core, Error, Event, Format, SendToKindle};

fn book(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(10))])
}

fn reopen(sandbox: &Sandbox) -> (Core, Vec<Event>) {
    let core = sandbox.core();
    let events = run(&core, Command::Restore);
    (core, events)
}

fn added(id: u64, source: &std::path::Path, title: &str) -> Event {
    Event::Added {
        id,
        source: source.to_path_buf(),
        info: info(title),
    }
}

fn completed(sandbox: &Sandbox, id: u64, name: &str) -> Event {
    Event::Completed {
        id,
        book: sandbox.books().join(name),
        book_parts: Vec::new(),
        missing: Vec::new(),
        send_to_kindle: None,
    }
}

#[test]
fn the_first_time_there_is_nothing_to_restore() {
    let sandbox = Sandbox::new();

    assert_eq!(reopen(&sandbox).1, []);
}

#[test]
fn the_queue_and_the_finished_books_come_back() {
    let sandbox = Sandbox::new();
    let done = book(&sandbox, "a.cbz");
    let waiting = book(&sandbox, "b.cbz");
    let removed = book(&sandbox, "c.cbz");
    let core = sandbox.core();
    add(&core, &[&done]);
    convert_queue(&core);
    add(&core, &[&waiting, &removed]);
    run(&core, Command::Remove { id: 3 });
    drop(core);

    let (core, events) = reopen(&sandbox);

    assert_eq!(
        events,
        [
            added(1, &done, "a"),
            completed(&sandbox, 1, "a.mobi"),
            added(2, &waiting, "b"),
        ]
    );
    // Nada começa sozinho, e um Livro novo não repete o número de outro.
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi"]);
    let new = book(&sandbox, "d.cbz");
    assert_eq!(add(&core, &[&new]), [added(3, &new, "d")]);
}

#[test]
fn a_failure_is_still_shown_after_reopening() {
    let sandbox = Sandbox::new();
    let source = sandbox.dir.path().join("a.cbz");
    fs::write(&source, b"isto nao e um zip").unwrap();
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);

    let (_, events) = reopen(&sandbox);

    assert!(matches!(
        events.as_slice(),
        [
            Event::Added { .. },
            Event::Failed {
                id: 1,
                error: Error::UnreadableSource { .. }
            }
        ]
    ));
}

#[test]
fn an_interrupted_book_waits_again_and_leaves_no_partial_files() {
    let sandbox = Sandbox::new();
    let source = book(&sandbox, "a.cbz");
    let core = sandbox.core();
    add(&core, &[&source]);
    // O que está gravado no meio da conversão é o que um fechamento deixa.
    let mut saved = Vec::new();
    core.execute(
        Command::ConvertQueue {
            format: Format::Mobi,
        },
        |event| {
            if matches!(event, Event::Progress { done: 1, .. }) {
                saved = fs::read(sandbox.data().join("fila.json")).unwrap();
            }
        },
    );
    fs::write(sandbox.data().join("fila.json"), saved).unwrap();
    fs::remove_file(sandbox.books().join("a.mobi")).unwrap();
    let job = sandbox.work().join("job-1-2-3");
    fs::create_dir_all(&job).unwrap();
    fs::write(job.join("livro.epub"), b"pela metade").unwrap();
    fs::write(sandbox.books().join(".tanko-1-0.tmp"), b"pela metade").unwrap();
    fs::write(sandbox.books().join("do usuario.tmp"), b"nao e nosso").unwrap();

    let (core, events) = reopen(&sandbox);

    assert_eq!(events, [added(1, &source, "a")]);
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["do usuario.tmp"]);
    convert_queue(&core);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["a.mobi", "do usuario.tmp"]
    );
}

#[test]
fn a_missing_source_is_reported_and_can_be_located() {
    let sandbox = Sandbox::new();
    let old = book(&sandbox, "a.cbz");
    add(&sandbox.core(), &[&old]);
    let new = sandbox.dir.path().join("movido.cbz");
    fs::rename(&old, &new).unwrap();

    let (core, events) = reopen(&sandbox);
    assert_eq!(
        events,
        [
            added(1, &old, "a"),
            Event::Failed {
                id: 1,
                error: Error::SourceNotFound
            },
        ]
    );

    let located = run(
        &core,
        Command::Locate {
            id: 1,
            sources: vec![new.clone()],
        },
    );
    assert_eq!(
        located,
        [Event::Located {
            id: 1,
            source: new.clone(),
            info: info("movido")
        }]
    );
    assert_eq!(reopen(&sandbox).1, [added(1, &new, "movido")]);
}

#[test]
fn a_source_that_comes_back_stops_being_reported() {
    let sandbox = Sandbox::new();
    let source = book(&sandbox, "a.cbz");
    let core = sandbox.core();
    add(&core, &[&source]);
    fs::remove_file(&source).unwrap();
    convert_queue(&core);
    book(&sandbox, "a.cbz");

    assert_eq!(reopen(&sandbox).1, [added(1, &source, "a")]);
}

#[test]
fn locating_a_source_already_waiting_does_not_leave_two_books() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let second = book(&sandbox, "b.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &second]);

    let events = run(
        &core,
        Command::Locate {
            id: 1,
            sources: vec![second.clone()],
        },
    );

    assert_eq!(events, [Event::Removed { id: 1 }]);
    assert_eq!(reopen(&sandbox).1, [added(2, &second, "b")]);
}

#[test]
fn clearing_finished_books_never_deletes_files() {
    let sandbox = Sandbox::new();
    let sources = ["a.cbz", "b.cbz", "c.cbz"].map(|name| book(&sandbox, name));
    let core = sandbox.core();
    add(&core, &[&sources[0], &sources[1], &sources[2]]);
    convert_queue(&core);
    let waiting = book(&sandbox, "d.cbz");
    add(&core, &[&waiting]);

    assert_eq!(
        run(&core, Command::Remove { id: 2 }),
        [Event::Removed { id: 2 }]
    );
    assert_eq!(
        run(&core, Command::ClearDone),
        [Event::Removed { id: 1 }, Event::Removed { id: 3 }]
    );

    assert_eq!(reopen(&sandbox).1, [added(4, &waiting, "d")]);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["a.mobi", "b.mobi", "c.mobi"]
    );
    assert!(sources.iter().all(|s| s.exists()));
}

#[test]
fn damaged_data_does_not_stop_the_app_from_opening() {
    for data in [
        &b""[..],
        b"lixo \x00\xff",
        b"[1, 2]",
        br#"{"books": "nenhum"}"#,
    ] {
        let sandbox = Sandbox::new();
        fs::create_dir_all(sandbox.data()).unwrap();
        fs::write(sandbox.data().join("fila.json"), data).unwrap();

        let (core, events) = reopen(&sandbox);

        assert_eq!(events, [Event::SavedDataDamaged]);
        add(&core, &[&book(&sandbox, "a.cbz")]);
        assert_eq!(reopen(&sandbox).1.len(), 1);
        assert_eq!(
            fs::read(sandbox.data().join("fila.json.corrompido")).unwrap(),
            data
        );
    }
}

#[test]
fn a_damaged_record_does_not_take_the_others_with_it() {
    let sandbox = Sandbox::new();
    let source = book(&sandbox, "a.cbz");
    fs::create_dir_all(sandbox.data()).unwrap();
    let data = serde_json::json!({ "books": [
        { "id": "um" },
        { "id": 7, "source": { "path": source }, "title": "Título corrigido" },
    ]});
    fs::write(sandbox.data().join("fila.json"), data.to_string()).unwrap();

    let (_, events) = reopen(&sandbox);

    assert_eq!(
        events,
        [
            Event::SavedDataDamaged,
            added(7, &source, "Título corrigido")
        ]
    );
}

#[test]
fn a_change_that_cannot_be_saved_still_happens_and_is_reported() {
    let sandbox = Sandbox::new();
    // Um arquivo onde deveria haver a pasta de dados.
    fs::write(sandbox.data(), b"").unwrap();
    let source = book(&sandbox, "a.cbz");

    let events = add(&sandbox.core(), &[&source]);

    assert!(matches!(
        events.as_slice(),
        [
            Event::Added { .. },
            Event::NotSaved {
                error: Error::Write { .. }
            }
        ]
    ));
}

#[test]
fn folders_and_loose_images_come_back_and_are_still_converted() {
    let sandbox = Sandbox::new();
    let folder = sandbox.dir.path().join("Pasta v1.5");
    let loose = sandbox.dir.path().join("soltas");
    for dir in [&folder, &loose] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("1.jpg"), jpeg(10)).unwrap();
        fs::write(dir.join("2.jpg"), jpeg(20)).unwrap();
    }
    let images = [loose.join("1.jpg"), loose.join("2.jpg")];
    add(&sandbox.core(), &[&folder, &images[0], &images[1]]);

    let (core, events) = reopen(&sandbox);

    assert_eq!(
        events,
        [
            added(1, &folder, "Pasta v1.5"),
            added(2, &images[0], "soltas")
        ]
    );
    convert_queue(&core);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["Pasta v1.5.mobi", "soltas.mobi"]
    );
}

#[test]
fn loose_images_are_missing_if_any_one_is_and_can_be_located_together() {
    let sandbox = Sandbox::new();
    let images = ["1.jpg", "2.jpg"].map(|name| sandbox.dir.path().join(name));
    for path in &images {
        fs::write(path, jpeg(10)).unwrap();
    }
    add(&sandbox.core(), &[&images[0], &images[1]]);
    let moved = sandbox.dir.path().join("3.jpg");
    fs::rename(&images[1], &moved).unwrap();

    let (core, events) = reopen(&sandbox);
    assert!(matches!(
        events.last(),
        Some(Event::Failed {
            error: Error::SourceNotFound,
            ..
        })
    ));

    run(
        &core,
        Command::Locate {
            id: 1,
            sources: vec![images[0].clone(), moved],
        },
    );
    assert_eq!(reopen(&sandbox).1.len(), 1);
}

#[test]
fn a_finished_epub_still_offers_send_to_kindle_after_reopening() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    add(&core, &[&book(&sandbox, "a.cbz")]);
    run(
        &core,
        Command::ConvertQueue {
            format: Format::Epub,
        },
    );

    let (_, events) = reopen(&sandbox);

    assert_eq!(
        events.last(),
        Some(&Event::Completed {
            id: 1,
            book: sandbox.books().join("a.epub"),
            book_parts: Vec::new(),
            missing: Vec::new(),
            send_to_kindle: Some(SendToKindle::Accepted),
        })
    );
}

#[test]
fn a_skipped_book_is_still_waiting_after_reopening() {
    let sandbox = Sandbox::new();
    let source = book(&sandbox, "a.cbz");
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);
    run(&core, Command::ClearDone);
    add(&core, &[&source]);
    convert_answering(&core, |_| (Choice::Skip, false));

    assert_eq!(reopen(&sandbox).1, [added(2, &source, "a")]);
}

#[test]
fn a_partial_copy_in_the_chosen_folder_is_removed_too() {
    let sandbox = Sandbox::new();
    let chosen = sandbox.dir.path().join("escolhida");
    fs::create_dir_all(&chosen).unwrap();
    run(
        &sandbox.core(),
        Command::SetDestination {
            folder: Some(chosen.clone()),
        },
    );
    fs::write(chosen.join(".tanko-1-0.tmp"), b"pela metade").unwrap();
    fs::write(chosen.join("do usuario.tmp"), b"nao e nosso").unwrap();

    reopen(&sandbox);

    assert_eq!(Sandbox::files_in(&chosen), ["do usuario.tmp"]);
}

#[test]
fn corrupt_images_and_missing_pages_are_remembered() {
    let sandbox = Sandbox::new();
    let source = sandbox.cbz("a.cbz", &[("1.jpg", jpeg(10)), ("2.jpg", b"lixo".to_vec())]);
    let core = sandbox.core();
    add(&core, &[&source]);
    convert_queue(&core);

    let (core, events) = reopen(&sandbox);
    let names = vec!["2.jpg".to_string()];
    assert_eq!(
        events.last(),
        Some(&Event::Failed {
            id: 1,
            error: Error::CorruptImages {
                names: names.clone()
            }
        })
    );

    run(
        &core,
        Command::ConvertAnyway {
            id: 1,
            format: Format::Mobi,
        },
    );
    assert_eq!(
        reopen(&sandbox).1.last(),
        Some(&Event::Completed {
            id: 1,
            book: sandbox.books().join("a.mobi"),
            book_parts: Vec::new(),
            missing: names,
            send_to_kindle: None,
        })
    );
}

#[test]
fn finished_books_come_back_in_the_order_they_were_converted() {
    let sandbox = Sandbox::new();
    let first = book(&sandbox, "a.cbz");
    let second = book(&sandbox, "b.cbz");
    let core = sandbox.core();
    add(&core, &[&first, &second]);
    for id in [2, 1] {
        run(
            &core,
            Command::ConvertSelected {
                ids: vec![id],
                format: Format::Mobi,
            },
        );
    }
    drop(core);

    let (_, events) = reopen(&sandbox);

    assert_eq!(
        events,
        [
            added(2, &second, "b"),
            completed(&sandbox, 2, "b.mobi"),
            added(1, &first, "a"),
            completed(&sandbox, 1, "a.mobi"),
        ]
    );
}

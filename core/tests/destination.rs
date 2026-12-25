mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

use support::{Sandbox, add, convert_answering, convert_queue, jpeg, read_mobi, run};
use tanko_core::{Choice, Command, Core, Error, Event, Format, Settings};

const OLD: &[u8] = b"do usuario";

fn convert_command() -> Command {
    Command::ConvertQueue {
        format: Format::Mobi,
    }
}

fn source(sandbox: &Sandbox, name: &str) -> PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(10))])
}

/// Fontes "a", "b" e "c" na Fila, com um arquivo antigo no lugar de cada Livro.
fn three_conflicts(sandbox: &Sandbox) -> Core {
    let sources = ["a.cbz", "b.cbz", "c.cbz"].map(|name| source(sandbox, name));
    let core = sandbox.core();
    add(&core, &sources.each_ref().map(PathBuf::as_path));
    fs::create_dir_all(sandbox.books()).unwrap();
    for name in ["a.mobi", "b.mobi", "c.mobi"] {
        fs::write(sandbox.books().join(name), OLD).unwrap();
    }
    core
}

fn asked(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Conflict { .. }))
        .count()
}

fn is_old(path: &Path) -> bool {
    fs::read(path).unwrap() == OLD
}

fn set_destination(core: &Core, folder: Option<&Path>) -> Vec<Event> {
    run(
        core,
        Command::SetDestination {
            folder: folder.map(Path::to_path_buf),
        },
    )
}

#[test]
fn each_of_the_three_choices_applies_to_its_book_only() {
    let sandbox = Sandbox::new();
    let core = three_conflicts(&sandbox);
    let mut choices = [Choice::Replace, Choice::Skip, Choice::KeepBoth].into_iter();

    let events = convert_answering(&core, |_| (choices.next().unwrap(), false));

    let books = sandbox.books();
    assert_eq!(asked(&events), 3);
    assert_eq!(
        Sandbox::files_in(&books),
        ["a.mobi", "b.mobi", "c (2).mobi", "c.mobi"]
    );
    assert_eq!(read_mobi(&books.join("a.mobi")).title, "a");
    assert!(is_old(&books.join("b.mobi")));
    assert!(is_old(&books.join("c.mobi")));
    assert_eq!(read_mobi(&books.join("c (2).mobi")).title, "c");
    assert!(events.contains(&Event::Skipped { id: 2 }));
    assert!(Sandbox::files_in(&sandbox.work()).is_empty());
}

#[test]
fn apply_to_all_lasts_until_the_end_of_that_conversion() {
    let sandbox = Sandbox::new();
    let core = three_conflicts(&sandbox);

    let events = convert_answering(&core, |_| (Choice::Skip, true));

    assert_eq!(asked(&events), 1);
    for name in ["a.mobi", "b.mobi", "c.mobi"] {
        assert!(is_old(&sandbox.books().join(name)));
    }
    // Os pulados continuam na Fila, e a conversão seguinte pergunta de novo.
    let again = convert_answering(&core, |_| (Choice::Replace, true));
    assert_eq!(asked(&again), 1);
    for name in ["a.mobi", "b.mobi", "c.mobi"] {
        assert!(!is_old(&sandbox.books().join(name)));
    }
}

#[test]
fn nothing_happens_to_the_file_until_the_answer_comes() {
    let sandbox = Sandbox::new();
    let core = three_conflicts(&sandbox);
    let target = sandbox.books().join("a.mobi");
    let (asked, question) = mpsc::channel();

    std::thread::scope(|scope| {
        scope.spawn(|| {
            core.execute(convert_command(), |event| {
                if let Event::Conflict { id, book } = event {
                    asked.send((id, book)).unwrap();
                }
            });
        });
        let (id, book) = question.recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(book, target);
        std::thread::sleep(Duration::from_millis(200));
        assert!(is_old(&target));
        // A resposta de outra pergunta não vale.
        for (id, choice) in [(id + 1, Choice::Replace), (id, Choice::Skip)] {
            run(
                &core,
                Command::ResolveConflict {
                    id,
                    choice,
                    apply_to_all: true,
                },
            );
        }
    });

    assert!(is_old(&target));
}

#[test]
fn a_file_that_appears_during_the_conversion_is_asked_about() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    add(&core, &[&source(&sandbox, "a.cbz")]);
    let target = sandbox.books().join("a.mobi");

    let mut events = Vec::new();
    core.execute(convert_command(), |event| {
        match &event {
            Event::Progress { done: 1, .. } => fs::write(&target, OLD).unwrap(),
            Event::Conflict { id, .. } => {
                run(
                    &core,
                    Command::ResolveConflict {
                        id: *id,
                        choice: Choice::Skip,
                        apply_to_all: false,
                    },
                );
            }
            _ => {}
        }
        events.push(event);
    });

    assert_eq!(asked(&events), 1);
    assert_eq!(events.last(), Some(&Event::Skipped { id: 1 }));
    assert!(is_old(&target));
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi"]);
}

#[test]
fn the_chosen_folder_is_used_and_remembered() {
    let sandbox = Sandbox::new();
    let chosen = sandbox.dir.path().join("kindle");
    fs::create_dir(&chosen).unwrap();
    let chosen_event = Event::Settings {
        folder: chosen.clone(),
        settings: Settings {
            destination: Some(chosen.clone()),
            ..Settings::default()
        },
    };

    assert_eq!(
        set_destination(&sandbox.core(), Some(&chosen)),
        std::slice::from_ref(&chosen_event)
    );
    // Outro núcleo, como ao reabrir o app.
    let core = sandbox.core();
    assert_eq!(run(&core, Command::LoadSettings), [chosen_event]);
    add(&core, &[&source(&sandbox, "a.cbz")]);
    convert_queue(&core);

    assert_eq!(Sandbox::files_in(&chosen), ["a.mobi"]);
    assert!(!sandbox.books().exists());

    assert_eq!(
        set_destination(&core, None),
        [Event::Settings {
            folder: sandbox.books(),
            settings: Settings::default()
        }]
    );
}

#[test]
fn choosing_a_format_and_a_folder_keeps_both_and_asks_per_format() {
    let sandbox = Sandbox::new();
    let chosen = sandbox.dir.path().join("kindle");
    fs::create_dir(&chosen).unwrap();
    let core = sandbox.core();
    set_destination(&core, Some(&chosen));
    let epub = Format::Epub;

    let events = run(&core, Command::SetFormat { format: epub });

    assert_eq!(
        events,
        [Event::Settings {
            folder: chosen.clone(),
            settings: Settings {
                format: epub,
                destination: Some(chosen.clone()),
                ..Settings::default()
            }
        }]
    );
    // Um MOBI com o mesmo nome não é conflito para o EPUB; um EPUB é.
    fs::write(chosen.join("a.mobi"), OLD).unwrap();
    fs::write(chosen.join("b.epub"), OLD).unwrap();
    add(
        &core,
        &[&source(&sandbox, "a.cbz"), &source(&sandbox, "b.cbz")],
    );
    let mut asked_about = Vec::new();
    core.execute(Command::ConvertQueue { format: epub }, |event| {
        if let Event::Conflict { id, book } = event {
            asked_about.push(book);
            let choice = Choice::Skip;
            run(
                &core,
                Command::ResolveConflict {
                    id,
                    choice,
                    apply_to_all: false,
                },
            );
        }
    });

    assert_eq!(asked_about, [chosen.join("b.epub")]);
    assert_eq!(Sandbox::files_in(&chosen), ["a.epub", "a.mobi", "b.epub"]);
}

#[test]
fn a_folder_that_does_not_exist_is_refused_and_not_created() {
    let sandbox = Sandbox::new();
    let gone = sandbox.dir.path().join("pendrive");
    let not_found = Error::FolderNotFound {
        folder: gone.display().to_string(),
    };
    let core = sandbox.core();

    assert_eq!(
        set_destination(&core, Some(&gone)),
        [Event::Rejected {
            error: not_found.clone()
        }]
    );

    // Uma pasta escolhida que some depois não é recriada em silêncio.
    fs::create_dir(&gone).unwrap();
    set_destination(&core, Some(&gone));
    fs::remove_dir(&gone).unwrap();
    add(&core, &[&source(&sandbox, "a.cbz")]);
    let events = convert_queue(&core);

    assert_eq!(
        events.last(),
        Some(&Event::Failed {
            id: 1,
            error: not_found
        })
    );
    assert!(!gone.exists());
}

#[cfg(unix)]
#[test]
fn a_folder_without_permission_is_reported() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let locked = sandbox.dir.path().join("trancada");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
    // O administrador grava em qualquer pasta; aí não há o que testar.
    if fs::write(locked.join("x"), b"").is_ok() {
        return;
    }

    let events = set_destination(&sandbox.core(), Some(&locked));

    assert_eq!(
        events,
        [Event::Rejected {
            error: Error::FolderDenied {
                folder: locked.display().to_string()
            }
        }]
    );
}

/// Fontes com estes nomes só existem fora do Windows, mas os títulos podem vir
/// de outros lugares.
#[cfg(unix)]
#[test]
fn titles_windows_would_refuse_become_valid_file_names() {
    let sandbox = Sandbox::new();
    let long = format!("{}.cbz", "á".repeat(120));
    let cases = [
        ("Re: Zero?.cbz", "Re- Zero.mobi".to_string()),
        ("<a> \"b\" | c*\\d.cbz", "(a) 'b' - c-d.mobi".to_string()),
        ("fim . ..cbz", "fim.mobi".to_string()),
        ("CON.cbz", "_CON.mobi".to_string()),
        ("com1.parte.cbz", "_com1.parte.mobi".to_string()),
        ("??.cbz", "Livro.mobi".to_string()),
        (long.as_str(), format!("{}.mobi", "á".repeat(100))),
    ];

    // O núcleo reaberto lembra dos Concluídos, então os números seguem.
    for (id, (name, expected)) in (1..).zip(cases) {
        let events = sandbox.convert(&source(&sandbox, name));

        assert_eq!(
            events.last(),
            Some(&Event::Completed {
                id,
                book: sandbox.books().join(expected),
                book_parts: Vec::new(),
                send_to_kindle: None,
                missing: vec![]
            }),
            "{name}"
        );
    }
}

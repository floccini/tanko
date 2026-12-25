mod support;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};

use support::{Sandbox, add, convert_answering, convert_queue, jpeg, run};
use tanko_core::{BookId, Choice, Command, Core, Event, Format};

fn book(sandbox: &Sandbox, name: &str) -> PathBuf {
    let path = sandbox.dir.path().join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    sandbox.cbz(name, &[("1.jpg", jpeg(10))])
}

/// Um núcleo com os Livros na Fila, que converte até `parallel` juntos.
fn queued(sandbox: &Sandbox, parallel: usize, names: &[&str]) -> Core {
    let core = sandbox.core().with_parallel_books(parallel);
    for name in names {
        add(&core, &[&book(sandbox, name)]);
    }
    core
}

#[derive(Debug, PartialEq)]
enum Step {
    Started(BookId),
    Ended(BookId),
}

fn steps(events: &[Event]) -> Vec<Step> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Started { id } => Some(Step::Started(*id)),
            Event::Completed { id, .. } | Event::Failed { id, .. } | Event::Skipped { id } => {
                Some(Step::Ended(*id))
            }
            _ => None,
        })
        .collect()
}

fn conflicts(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::Conflict { .. }))
        .count()
}

#[test]
fn books_are_converted_together_up_to_the_limit() {
    let sandbox = Sandbox::new();
    let core = queued(&sandbox, 2, &["a.cbz", "b.cbz", "c.cbz"]);

    let steps = steps(&convert_queue(&core));

    // Os dois primeiros começam juntos; o terceiro espera uma vaga.
    assert_eq!(steps[..2], [Step::Started(1), Step::Started(2)]);
    assert!(matches!(steps[2], Step::Ended(_)));
    assert_eq!(steps.len(), 6);
    assert_eq!(
        Sandbox::files_in(&sandbox.books()),
        ["a.mobi", "b.mobi", "c.mobi"]
    );
}

#[test]
fn a_failure_does_not_stop_the_books_made_with_it() {
    let sandbox = Sandbox::new();
    let core = queued(&sandbox, 3, &["a.cbz", "b.cbz", "c.cbz"]);
    std::fs::write(sandbox.dir.path().join("b.cbz"), b"isto nao e um zip").unwrap();

    let events = convert_queue(&core);

    let failed: Vec<BookId> = events
        .iter()
        .filter_map(|event| match event {
            Event::Failed { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(failed, [2]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "c.mobi"]);
}

#[test]
fn a_book_being_made_stays_and_one_waiting_for_room_can_leave() {
    let sandbox = Sandbox::new();
    let core = queued(&sandbox, 2, &["a.cbz", "b.cbz", "c.cbz"]);

    let mut during = Vec::new();
    let all = Command::ConvertQueue {
        format: Format::default(),
    };
    core.execute(all, |event| {
        if event == (Event::Started { id: 2 }) {
            for id in 1..=3 {
                during.extend(run(&core, Command::Remove { id }));
            }
        }
    });

    assert_eq!(during, [Event::Removed { id: 3 }]);
    assert_eq!(Sandbox::files_in(&sandbox.books()), ["a.mobi", "b.mobi"]);
}

#[test]
fn books_with_the_same_file_name_are_made_one_after_the_other() {
    let sandbox = Sandbox::new();
    let core = queued(&sandbox, 3, &["um/x.cbz", "dois/x.cbz", "y.cbz"]);

    let events = convert_answering(&core, |_| (Choice::KeepBoth, false));

    assert_eq!(conflicts(&events), 1);
    let steps = steps(&events);
    // O "y" não espera o xará dos outros.
    assert_eq!(steps[..2], [Step::Started(1), Step::Started(3)]);
    let at = |step| steps.iter().position(|s| *s == step).unwrap();
    assert!(at(Step::Started(2)) > at(Step::Ended(1)));
    assert_eq!(Sandbox::files_in(&sandbox.books()).len(), 3);
}

#[test]
fn an_answer_for_all_reaches_the_books_waiting_to_ask() {
    let sandbox = Sandbox::new();
    let names = ["a.cbz", "b.cbz", "c.cbz"];
    convert_queue(&queued(&sandbox, 3, &names));
    let core = queued(&sandbox, 3, &names);

    let events = convert_answering(&core, |_| (Choice::Skip, true));

    assert_eq!(conflicts(&events), 1);
    let skipped = events
        .iter()
        .filter(|event| matches!(event, Event::Skipped { .. }));
    assert_eq!(skipped.count(), 3);
}

#[test]
fn each_conflict_is_asked_and_answered_on_its_own() {
    let sandbox = Sandbox::new();
    let names = ["a.cbz", "b.cbz", "c.cbz"];
    convert_queue(&queued(&sandbox, 3, &names));
    let core = queued(&sandbox, 3, &names);

    let events = convert_answering(&core, |_| (Choice::KeepBoth, false));

    assert_eq!(conflicts(&events), 3);
    assert_eq!(Sandbox::files_in(&sandbox.books()).len(), 6);
}

#[test]
fn a_receiver_that_dies_at_a_question_does_not_leave_the_conversion_stuck() {
    let sandbox = Sandbox::new();
    let names = ["a.cbz", "b.cbz"];
    convert_queue(&queued(&sandbox, 2, &names));
    let core = queued(&sandbox, 2, &names);

    let died = catch_unwind(AssertUnwindSafe(|| {
        let all = Command::ConvertQueue {
            format: Format::default(),
        };
        core.execute(all, |event| {
            assert!(!matches!(event, Event::Conflict { .. }), "a tela se foi");
        });
    }));

    assert!(died.is_err());
    // A Fila ficou livre para outra conversão.
    let events = convert_answering(&core, |_| (Choice::Replace, true));
    assert_eq!(conflicts(&events), 1);
}

mod support;

use std::path::Path;

use support::{Sandbox, add, convert_queue, jpeg, run};
use tanko_core::{Command, Event, Format, Stage};

fn progress(events: &[Event]) -> Vec<(Stage, u8)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Progress { stage, percent, .. } => Some((stage.clone(), *percent)),
            _ => None,
        })
        .collect()
}

fn overall(events: &[Event]) -> Vec<u8> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Overall { percent } => Some(*percent),
            _ => None,
        })
        .collect()
}

fn unpacking(source: &str) -> Stage {
    Stage::Unpacking {
        source: source.into(),
    }
}

/// Os nomes das etapas, sem repetir as seguidas.
fn stages(events: &[Event]) -> Vec<Stage> {
    let mut stages: Vec<Stage> = progress(events).into_iter().map(|(s, _)| s).collect();
    stages.dedup();
    stages
}

fn never_goes_back(percents: &[u8]) -> bool {
    percents.windows(2).all(|pair| pair[0] <= pair[1])
}

fn two_pages(sandbox: &Sandbox, name: &str) -> std::path::PathBuf {
    sandbox.cbz(name, &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(20))])
}

#[test]
fn every_stage_is_reported_and_100_comes_with_the_book_written() {
    let sandbox = Sandbox::new();
    let source = two_pages(&sandbox, "p.cbz");

    let events = sandbox.convert(&source);

    let writing = Stage::Writing {
        format: Format::Mobi,
    };
    assert_eq!(
        progress(&events),
        [
            (unpacking("p"), 0),
            (unpacking("p"), 6),
            (unpacking("p"), 13),
            (Stage::Converting, 13),
            (Stage::Converting, 33),
            (Stage::Converting, 53),
            (writing.clone(), 53),
            (writing.clone(), 73),
            (writing.clone(), 93),
            (writing, 100),
        ]
    );
    assert!(matches!(events.last(), Some(Event::Completed { .. })));
    // Um Livro só não tem uma porcentagem à parte para a conversão.
    assert!(overall(&events).is_empty());
}

#[test]
fn progress_keeps_moving_while_the_book_is_written() {
    let sandbox = Sandbox::new();
    let images: Vec<(String, Vec<u8>)> =
        (0..6).map(|i| (format!("{i}.jpg"), jpeg(10 * i))).collect();
    let entries: Vec<(&str, Vec<u8>)> = images
        .iter()
        .map(|(name, data)| (name.as_str(), data.clone()))
        .collect();
    let source = sandbox.cbz("g.cbz", &entries);

    for format in [Format::Mobi, Format::Azw3] {
        let events = sandbox.convert_to(&source, format);
        let writing = progress(&events)
            .iter()
            .filter(|(stage, _)| *stage == Stage::Writing { format })
            .count();
        // A entrada, um passo por imagem e o fim.
        assert!(writing >= 7, "{format:?}: {writing}");
        std::fs::remove_dir_all(sandbox.books()).unwrap();
    }
}

#[test]
fn an_epub_is_written_without_the_long_stage_of_the_others() {
    let sandbox = Sandbox::new();
    let source = two_pages(&sandbox, "e.cbz");

    let events = sandbox.convert_to(&source, Format::Epub);

    let last: Vec<u8> = progress(&events).iter().map(|(_, p)| *p).collect();
    assert!(never_goes_back(&last));
    assert_eq!(last.last(), Some(&100));
    assert_eq!(
        stages(&events),
        [
            unpacking("e"),
            Stage::Converting,
            Stage::Writing {
                format: Format::Epub
            }
        ]
    );
}

#[test]
fn a_join_unpacks_one_source_at_a_time() {
    let sandbox = Sandbox::new();
    let first = two_pages(&sandbox, "vol1.cbz");
    let second = sandbox.seven_z("vol2.cb7", &[("1.jpg", jpeg(30))], true);
    let core = sandbox.core();
    add(&core, &[&first, &second]);
    run(&core, Command::Join { ids: vec![1, 2] });

    let events = convert_queue(&core);

    assert_eq!(
        stages(&events)[..3],
        [unpacking("vol1"), unpacking("vol2"), Stage::Converting]
    );
}

#[test]
fn without_contrast_the_unpacking_is_still_named() {
    let sandbox = Sandbox::new();
    sandbox.select("original");
    let source = sandbox.seven_z("s.cb7", &[("1.jpg", jpeg(30))], true);

    let events = sandbox.convert(&source);

    assert_eq!(stages(&events)[0], unpacking("s"));
    assert!(progress(&events).iter().any(|(s, p)| {
        *s == unpacking("s") && *p > 0 // a descompactação conta
    }));
}

#[test]
fn the_whole_conversion_has_its_own_percent_with_more_than_one_book() {
    let sandbox = Sandbox::new();
    let core = sandbox.core();
    let books: Vec<_> = ["a.cbz", "b.cbz", "c.cbz"]
        .iter()
        .map(|name| two_pages(&sandbox, name))
        .collect();
    let paths: Vec<&Path> = books.iter().map(|p| p.as_path()).collect();
    add(&core, &paths);
    // O do meio falha, e conta como acabado.
    std::fs::write(&books[1], b"isto nao e um zip").unwrap();

    let events = convert_queue(&core);

    let percents = overall(&events);
    assert_eq!(percents.first(), Some(&0));
    assert_eq!(percents.last(), Some(&100));
    assert!(never_goes_back(&percents));
    // 100 só depois de o último estar gravado.
    let at = |wanted: fn(&Event) -> bool| events.iter().rposition(wanted).unwrap();
    assert!(
        at(|e| matches!(e, Event::Overall { percent: 100 }))
            > at(|e| matches!(e, Event::Completed { .. }))
    );
}

#[test]
fn books_converted_together_each_report_their_own_progress() {
    let sandbox = Sandbox::new();
    let core = sandbox.core().with_parallel_books(2);
    let (a, b) = (two_pages(&sandbox, "a.cbz"), two_pages(&sandbox, "b.cbz"));
    add(&core, &[&a, &b]);

    let events = convert_queue(&core);

    for (book, name) in [(1, "a"), (2, "b")] {
        let own: Vec<(&Stage, u8)> = events
            .iter()
            .filter_map(|event| match event {
                Event::Progress { id, stage, percent } if *id == book => Some((stage, *percent)),
                _ => None,
            })
            .collect();
        assert_eq!(*own[0].0, unpacking(name));
        assert_eq!(own.last().unwrap().1, 100);
        assert!(own.windows(2).all(|pair| pair[0].1 <= pair[1].1));
    }
    assert_eq!(overall(&events).last(), Some(&100));
}

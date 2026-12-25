//! Envio a um Kindle MTP, simulado em uma pasta pelo aparelho virtual do
//! `mtp-rs`: a mesma conversa que o app tem com um de verdade.

mod support;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use mtp_rs::MtpDeviceInfo;
use mtp_rs::virtual_device::{VirtualDeviceConfig, VirtualStorageConfig, register_virtual_device};
use support::{Sandbox, add, jpeg, run};
use tanko_core::{BookId, Choice, Command, Core, Error, Event, Format, Mtp};

struct Simulated {
    info: MtpDeviceInfo,
    plugged: Arc<AtomicBool>,
    root: PathBuf,
}

impl Simulated {
    fn unplug(&self) {
        self.plugged.store(false, Ordering::SeqCst);
    }

    fn files(&self, folder: &str) -> Vec<String> {
        Sandbox::files_in(&self.root.join(folder))
    }
}

/// O cabo do teste: vê o aparelho virtual enquanto ele está ligado.
struct Cable {
    info: MtpDeviceInfo,
    plugged: Arc<AtomicBool>,
}

impl Mtp for Cable {
    fn devices(&self) -> Vec<MtpDeviceInfo> {
        let plugged = self.plugged.load(Ordering::SeqCst);
        plugged.then(|| self.info.clone()).into_iter().collect()
    }
}

struct Setup {
    model: &'static str,
    folders: &'static [&'static str],
    capacity: u64,
    rename: bool,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            model: "Kindle Paperwhite",
            folders: &["documents", "system"],
            capacity: 1 << 30,
            rename: true,
        }
    }
}

fn plug(sandbox: &Sandbox, setup: Setup) -> Simulated {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = sandbox.dir.path().join("kindle");
    for folder in setup.folders {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let info = register_virtual_device(&VirtualDeviceConfig {
        manufacturer: "Amazon".into(),
        model: setup.model.into(),
        serial: format!("tanko-{}", NEXT.fetch_add(1, Ordering::SeqCst)),
        storages: vec![VirtualStorageConfig {
            description: "Internal Storage".into(),
            capacity: setup.capacity,
            backing_dir: root.clone(),
            read_only: false,
        }],
        supports_rename: setup.rename,
        watch_backing_dirs: false,
        ..Default::default()
    });
    Simulated {
        info,
        plugged: Arc::new(AtomicBool::new(true)),
        root,
    }
}

fn core(sandbox: &Sandbox, device: &Simulated) -> Core {
    sandbox.core().with_mtp(Cable {
        info: device.info.clone(),
        plugged: Arc::clone(&device.plugged),
    })
}

fn convert(core: &Core, sandbox: &Sandbox, names: &[&str]) -> Vec<(BookId, PathBuf)> {
    let sources: Vec<PathBuf> = names
        .iter()
        .enumerate()
        .map(|(i, name)| sandbox.cbz(&format!("{name}.cbz"), &[("1.jpg", jpeg(40 + i as u8))]))
        .collect();
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    add(core, &sources);
    let format = Format::Mobi;
    run(core, Command::ConvertQueue { format })
        .into_iter()
        .filter_map(|event| match event {
            Event::Completed { id, book, .. } => Some((id, book)),
            _ => None,
        })
        .collect()
}

fn ids(books: &[(BookId, PathBuf)]) -> Vec<BookId> {
    books.iter().map(|(id, _)| *id).collect()
}

fn send(core: &Core, books: &[(BookId, PathBuf)]) -> Vec<Event> {
    run(core, Command::SendByCable { ids: ids(books) })
}

fn send_answering(core: &Core, books: &[(BookId, PathBuf)], choice: Choice) -> Vec<Event> {
    let mut events = Vec::new();
    core.execute(Command::SendByCable { ids: ids(books) }, |event| {
        if let Event::DeviceConflict { id, .. } = event {
            let apply_to_all = false;
            let answer = Command::ResolveConflict {
                id,
                choice,
                apply_to_all,
            };
            core.execute(answer, |_| {});
        }
        events.push(event);
    });
    events
}

fn finished(sent: usize, connected: bool) -> Event {
    Event::SendFinished { sent, connected }
}

fn connected(core: &Core) -> bool {
    run(core, Command::DetectKindle)[0] == Event::Kindle { connected: true }
}

#[test]
fn a_kindle_is_noticed_and_other_devices_are_not() {
    let sandbox = Sandbox::new();
    for (model, expected) in [("Kindle Paperwhite", true), ("Kindle Fire", false)] {
        let device = plug(
            &sandbox,
            Setup {
                model,
                ..Setup::default()
            },
        );
        let core = core(&sandbox, &device);
        assert_eq!(connected(&core), expected, "{model}");
        device.unplug();
        assert!(!connected(&core));
    }
}

#[test]
fn a_book_and_its_cover_are_copied() {
    // Com e sem o nome temporário: nem todo aparelho deixa renomear.
    for rename in [true, false] {
        let sandbox = Sandbox::new();
        let device = plug(
            &sandbox,
            Setup {
                rename,
                ..Setup::default()
            },
        );
        let core = core(&sandbox, &device);
        let books = convert(&core, &sandbox, &["Um"]);
        let (id, book) = books[0].clone();
        let mut steps = Vec::new();

        let events = send(&core, &books);
        for event in &events {
            if let Event::Sending { done, total, .. } = event {
                steps.push((*done, *total));
            }
        }

        let size = fs::metadata(&book).unwrap().len();
        assert_eq!(steps.last(), Some(&(size, size)), "{events:?}");
        assert!(
            events.contains(&Event::Sent { id, cover: true }),
            "{events:?}"
        );
        assert_eq!(events.last(), Some(&finished(1, true)));
        assert_eq!(device.files("documents"), ["Um.mobi"]);
        let copy = device.root.join("documents/Um.mobi");
        assert_eq!(fs::read(copy).unwrap(), fs::read(&book).unwrap());
        let [thumbnail] = &device.files("system/thumbnails")[..] else {
            panic!("esperava uma miniatura");
        };
        assert!(thumbnail.ends_with("_PDOC_portrait.jpg"), "{thumbnail}");
        // De novo, a miniatura é trocada, não duplicada.
        send_answering(&core, &books, Choice::Replace);
        assert_eq!(device.files("system/thumbnails").len(), 1);
    }
}

#[test]
fn a_book_already_on_the_kindle_is_replaced_skipped_or_kept_beside() {
    for (choice, rename, expected, copied) in [
        (Choice::Replace, true, vec!["um.mobi"], true),
        (Choice::Replace, false, vec!["um.mobi"], true),
        (Choice::Skip, true, vec!["um.mobi"], false),
        (
            Choice::KeepBoth,
            true,
            vec!["Um (2).mobi", "um.mobi"],
            false,
        ),
    ] {
        let sandbox = Sandbox::new();
        let device = plug(
            &sandbox,
            Setup {
                rename,
                ..Setup::default()
            },
        );
        let core = core(&sandbox, &device);
        let books = convert(&core, &sandbox, &["Um"]);
        // Para o Kindle, maiúsculas não fazem outro nome.
        fs::write(device.root.join("documents/um.mobi"), b"o antigo").unwrap();

        let events = send_answering(&core, &books, choice);

        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::DeviceConflict { .. }))
        );
        let mut names = device.files("documents");
        if choice == Choice::Replace {
            // O nome passa a ser o do Livro.
            assert_eq!(names, ["Um.mobi"]);
            names = vec!["um.mobi".into()];
        }
        assert_eq!(names, expected, "{choice:?}");
        let old = fs::read(device.root.join("documents/um.mobi")).ok();
        let replaced = old.as_deref() != Some(b"o antigo");
        assert_eq!(replaced, copied, "{choice:?}");
    }
}

#[test]
fn what_an_interrupted_copy_left_is_removed_on_the_next_send() {
    let sandbox = Sandbox::new();
    let device = plug(&sandbox, Setup::default());
    let core = core(&sandbox, &device);
    let books = convert(&core, &sandbox, &["Um"]);
    fs::write(device.root.join("documents/.tanko-1-0.tmp"), b"metade").unwrap();

    send(&core, &books);

    assert_eq!(device.files("documents"), ["Um.mobi"]);
}

#[test]
fn a_book_that_does_not_fit_leaves_nothing_on_the_kindle() {
    let sandbox = Sandbox::new();
    let device = plug(
        &sandbox,
        Setup {
            capacity: 10,
            ..Setup::default()
        },
    );
    let core = core(&sandbox, &device);
    let books = convert(&core, &sandbox, &["Um"]);

    let events = send(&core, &books);

    assert!(events.contains(&Event::SendFailed {
        id: books[0].0,
        error: Error::DeviceFull
    }));
    assert!(device.files("documents").is_empty());
}

#[test]
fn unplugging_in_the_middle_of_a_send_is_reported() {
    let sandbox = Sandbox::new();
    let device = plug(&sandbox, Setup::default());
    let core = core(&sandbox, &device);
    let books = convert(&core, &sandbox, &["Um", "Dois"]);
    let mut events = Vec::new();

    core.execute(Command::SendByCable { ids: ids(&books) }, |event| {
        if matches!(event, Event::Sent { .. }) {
            device.unplug();
        }
        events.push(event);
    });

    assert!(events.contains(&Event::SendFailed {
        id: books[1].0,
        error: Error::DeviceDisconnected
    }));
    assert_eq!(events.last(), Some(&finished(1, false)));
    // Os Livros vão na ordem em que ficaram prontos.
    let first = books[0].1.file_name().unwrap().to_string_lossy();
    assert_eq!(device.files("documents"), [first]);
}

#[test]
fn a_kindle_that_does_not_show_its_files_says_so() {
    let sandbox = Sandbox::new();
    let device = plug(
        &sandbox,
        Setup {
            folders: &[""],
            ..Setup::default()
        },
    );
    let core = core(&sandbox, &device);
    let books = convert(&core, &sandbox, &["Um"]);

    assert_eq!(
        send(&core, &books),
        [Event::Rejected {
            error: Error::DeviceLocked
        }]
    );
}

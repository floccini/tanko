//! EPUB como Fonte: a ordem, os Capítulos e os dados vêm do arquivo.

mod support;

use support::{Sandbox, add, jpeg, read_mobi, run, without_density};
use tanko_core::{Command, Details, Error, Event, Format};

fn page(shade: u8) -> Vec<u8> {
    without_density(&jpeg(shade))
}

/// Uma página XHTML só com a imagem.
fn picture(image: &str) -> String {
    xhtml(&format!(
        r#"<div><img src="../img/{image}" alt="1"/></div>"#
    ))
}

fn xhtml(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Página</title></head><body>{body}</body></html>"#
    )
}

/// Um EPUB com os documentos em `Text/`, na ordem de leitura dada.
struct Epub {
    metadata: String,
    documents: Vec<(String, String)>,
    images: Vec<(String, u8)>,
    toc: Vec<(String, String)>,
    ncx: bool,
    extra: Vec<(String, String)>,
}

impl Epub {
    /// Uma página por imagem, com os nomes fora da ordem alfabética.
    fn new(images: &[(&str, u8)]) -> Self {
        Self {
            metadata: String::new(),
            documents: images
                .iter()
                .enumerate()
                .map(|(i, (name, _))| (format!("p{i}.xhtml"), picture(name)))
                .collect(),
            images: images.iter().map(|(n, s)| (n.to_string(), *s)).collect(),
            toc: Vec::new(),
            ncx: false,
            extra: Vec::new(),
        }
    }

    fn write(&self, sandbox: &Sandbox, name: &str) -> std::path::PathBuf {
        let mut manifest = String::new();
        let mut spine = String::new();
        for (i, (file, _)) in self.documents.iter().enumerate() {
            manifest += &format!(
                r#"<item id="d{i}" href="Text/{file}" media-type="application/xhtml+xml"/>"#
            );
            spine += &format!(r#"<itemref idref="d{i}"/>"#);
        }
        for (i, (file, _)) in self.images.iter().enumerate() {
            manifest += &format!(r#"<item id="i{i}" href="img/{file}" media-type="image/jpeg"/>"#);
        }
        if self.ncx {
            manifest += r#"<item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>"#;
        } else {
            manifest += r#"<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>"#;
        }
        let package = format!(
            r#"<?xml version="1.0"?>
<package version="3.0" xmlns="http://www.idpf.org/2007/opf">
<metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">{}</metadata>
<manifest>{manifest}</manifest>
<spine toc="ncx">{spine}</spine></package>"#,
            self.metadata
        );
        let toc = if self.ncx {
            let points: String = self
                .toc
                .iter()
                .map(|(file, label)| {
                    format!(
                        r#"<navPoint><navLabel><text>{label}</text></navLabel><content src="Text/{file}"/></navPoint>"#
                    )
                })
                .collect();
            (
                "OEBPS/toc.ncx",
                format!(
                    r#"<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/"><navMap>{points}</navMap></ncx>"#
                ),
            )
        } else {
            let links: String = self
                .toc
                .iter()
                .map(|(file, label)| format!(r#"<li><a href="Text/{file}#x">{label}</a></li>"#))
                .collect();
            (
                "OEBPS/nav.xhtml",
                xhtml(&format!(r#"<nav epub:type="toc"><ol>{links}</ol></nav>"#)),
            )
        };
        let container = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let mut entries: Vec<(String, Vec<u8>)> = vec![
            ("mimetype".into(), b"application/epub+zip".to_vec()),
            ("META-INF/container.xml".into(), container.into()),
            ("OEBPS/content.opf".into(), package.into_bytes()),
            (toc.0.into(), toc.1.into_bytes()),
        ];
        for (file, text) in &self.documents {
            entries.push((format!("OEBPS/Text/{file}"), text.clone().into_bytes()));
        }
        for (file, shade) in &self.images {
            entries.push((format!("OEBPS/img/{file}"), jpeg(*shade)));
        }
        for (file, text) in &self.extra {
            entries.push((file.clone(), text.clone().into_bytes()));
        }
        let entries: Vec<(&str, Vec<u8>)> = entries
            .iter()
            .map(|(name, data)| (name.as_str(), data.clone()))
            .collect();
        sandbox.cbz(name, &entries)
    }
}

fn pages(events: &[Event]) -> Vec<Vec<u8>> {
    match events
        .iter()
        .rev()
        .find(|e| !matches!(e, Event::Overall { .. }))
    {
        Some(Event::Completed { book, .. }) => read_mobi(book).pages,
        other => panic!("esperava um Livro, veio {other:?}"),
    }
}

fn failure(events: &[Event]) -> Error {
    match events
        .iter()
        .rev()
        .find(|e| !matches!(e, Event::Overall { .. }))
    {
        Some(Event::Failed { error, .. }) => error.clone(),
        other => panic!("esperava uma falha, veio {other:?}"),
    }
}

fn added(events: &[Event]) -> Details {
    match events.first() {
        Some(Event::Added { info, .. }) => info.details.clone(),
        other => panic!("esperava a Fonte na Fila, veio {other:?}"),
    }
}

#[test]
fn the_images_follow_the_reading_order_and_the_source_is_untouched() {
    for name in ["obra.epub", "obra.cbz"] {
        let sandbox = Sandbox::original();
        let source =
            Epub::new(&[("z.jpg", 10), ("a.jpg", 90), ("m.jpg", 200)]).write(&sandbox, name);
        let before = std::fs::read(&source).unwrap();

        let converted = pages(&sandbox.convert(&source));

        assert_eq!(converted, [page(10), page(90), page(200)], "{name}");
        assert_eq!(std::fs::read(&source).unwrap(), before);
    }
}

#[test]
fn an_svg_page_and_a_repeated_image_count_as_one_picture() {
    let sandbox = Sandbox::original();
    let mut epub = Epub::new(&[("1.jpg", 10), ("2.jpg", 90)]);
    epub.documents[0].1 = xhtml(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><title>capa</title><image xlink:href="../img/1.jpg"/></svg>"#,
    );
    epub.documents[1].1 =
        xhtml(r#"<div><img src="../img/2.jpg"/>&nbsp;</div><div><img src="../img/2.jpg"/></div>"#);
    // A mesma página outra vez, como uma folha em branco repetida.
    epub.documents.push(("p2.xhtml".into(), picture("1.jpg")));
    let source = epub.write(&sandbox, "a.epub");

    let converted = pages(&sandbox.convert(&source));

    assert_eq!(converted, [page(10), page(90), page(10)]);
}

#[test]
fn the_table_of_contents_becomes_chapters() {
    for ncx in [false, true] {
        let sandbox = Sandbox::original();
        let mut epub = Epub::new(&[("1.jpg", 10), ("2.jpg", 90), ("3.jpg", 200)]);
        epub.ncx = ncx;
        epub.toc = vec![
            ("p0.xhtml".into(), "Um".into()),
            ("p2.xhtml".into(), "Dois".into()),
        ];
        let source = epub.write(&sandbox, "a.epub");

        let events = sandbox.convert_to(&source, Format::Epub);

        let book = events
            .iter()
            .find_map(|e| match e {
                Event::Completed { book, .. } => Some(book),
                _ => None,
            })
            .unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(book).unwrap()).unwrap();
        let toc = std::io::read_to_string(zip.by_name("OEBPS/toc.ncx").unwrap()).unwrap();
        let chapter = |label: &str, page: &str| {
            toc.contains(&format!(
                r#"<navLabel><text>{label}</text></navLabel><content src="{page}"/>"#
            ))
        };
        assert!(chapter("Um", "p00000.xhtml"), "{toc}");
        assert!(chapter("Dois", "p00002.xhtml"), "{toc}");
    }
}

#[test]
fn title_and_author_come_from_the_file_and_can_be_corrected() {
    let sandbox = Sandbox::original();
    let mut epub = Epub::new(&[("1.jpg", 10)]);
    epub.metadata = r#"<dc:title>Obra Longa v03</dc:title><dc:creator opf:role="ill">Outra</dc:creator><dc:creator opf:role="aut">Fulana</dc:creator>"#.into();
    let source = epub.write(&sandbox, "download-123.epub");
    let core = sandbox.core();

    let details = added(&add(&core, &[&source]));

    assert_eq!(details.series, "Obra Longa");
    assert_eq!(details.volume, Some(3));
    assert_eq!(details.author, "Fulana");
    let edited = run(
        &core,
        Command::Edit {
            id: 1,
            details: Details {
                title: "Outro".into(),
                ..Details::default()
            },
        },
    );
    assert!(
        matches!(&edited[..], [Event::Edited { info, .. }, ..] if info.details.title == "Outro"),
        "{edited:?}"
    );
}

#[test]
fn a_calibre_series_and_a_placeholder_author() {
    let sandbox = Sandbox::original();
    let mut epub = Epub::new(&[("1.jpg", 10)]);
    epub.metadata = r#"<dc:title>O começo</dc:title><dc:creator>Unknown</dc:creator><meta name="calibre:series" content="Saga"/><meta name="calibre:series_index" content="2.0"/>"#.into();
    let source = epub.write(&sandbox, "a.epub");

    let details = added(&add(&sandbox.core(), &[&source]));

    assert_eq!(details.name(), "Saga v02 - O começo");
    assert_eq!(details.author, "");
}

#[test]
fn a_page_that_is_not_just_one_picture_is_refused() {
    let cases = [
        xhtml("<p>Era uma vez</p>"),
        xhtml(r#"<img src="../img/1.jpg"/><p>Legenda</p>"#),
        xhtml(r#"<img src="../img/1.jpg"/><img src="../img/2.jpg"/>"#),
        xhtml("<div/>"),
    ];
    for body in cases {
        let sandbox = Sandbox::original();
        let mut epub = Epub::new(&[("1.jpg", 10), ("2.jpg", 90)]);
        epub.documents[1] = ("texto.xhtml".into(), body);
        let source = epub.write(&sandbox, "a.epub");

        let error = failure(&sandbox.convert(&source));

        assert_eq!(
            error,
            Error::PageNotImage {
                page: "2 (texto.xhtml)".into()
            }
        );
    }
}

#[test]
fn drm_is_refused_but_font_obfuscation_is_not() {
    let encryption = |algorithm: &str| {
        format!(
            r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#"><enc:EncryptedData><enc:EncryptionMethod Algorithm="{algorithm}"/></enc:EncryptedData></encryption>"#
        )
    };
    let protected = [
        ("META-INF/rights.xml", "<rights/>".to_string()),
        (
            "META-INF/encryption.xml",
            encryption("http://www.w3.org/2001/04/xmlenc#aes128-cbc"),
        ),
    ];
    for (file, text) in protected {
        let sandbox = Sandbox::original();
        let mut epub = Epub::new(&[("1.jpg", 10)]);
        epub.extra = vec![(file.into(), text)];
        let source = epub.write(&sandbox, "a.epub");

        assert_eq!(failure(&sandbox.convert(&source)), Error::DrmProtected);
    }
    let sandbox = Sandbox::original();
    let mut epub = Epub::new(&[("1.jpg", 10)]);
    epub.extra = vec![(
        "META-INF/encryption.xml".into(),
        encryption("http://www.idpf.org/2008/embedding"),
    )];
    let source = epub.write(&sandbox, "a.epub");
    assert_eq!(pages(&sandbox.convert(&source)), [page(10)]);
}

#[test]
fn a_book_made_by_the_app_can_be_a_source_again() {
    let sandbox = Sandbox::original();
    let cbz = sandbox.cbz("Obra.cbz", &[("1.jpg", jpeg(10)), ("2.jpg", jpeg(90))]);
    let events = sandbox.convert_to(&cbz, Format::Epub);
    let epub = events
        .iter()
        .find_map(|e| match e {
            Event::Completed { book, .. } => Some(book.clone()),
            _ => None,
        })
        .unwrap();

    let again = Sandbox::original();

    assert_eq!(pages(&again.convert(&epub)), [page(10), page(90)]);
}

#[test]
fn epubs_in_a_folder_are_one_book_each() {
    let sandbox = Sandbox::original();
    for name in ["obra/1.epub", "obra/2.epub"] {
        std::fs::create_dir_all(sandbox.dir.path().join("obra")).unwrap();
        Epub::new(&[("1.jpg", 10)]).write(&sandbox, name);
    }

    let events = add(&sandbox.core(), &[&sandbox.dir.path().join("obra")]);

    let books = events
        .iter()
        .filter(|e| matches!(e, Event::Added { .. }))
        .count();
    assert_eq!(books, 2);
}

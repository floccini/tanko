//! PDF escaneado como Fonte: uma imagem por página.

mod support;

use std::{
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, write::ZlibEncoder};
use image::{ImageFormat, RgbImage};
use support::{Sandbox, add, jpeg, read_mobi, run, without_density};
use tanko_core::{Command, Error, Event};

/// Monta um PDF objeto por objeto. Os objetos 1 e 2 são o catálogo e a árvore
/// de páginas.
#[derive(Default)]
struct Pdf {
    objects: Vec<Vec<u8>>,
    pages: Vec<usize>,
    catalog: String,
    info: Option<usize>,
}

impl Pdf {
    fn new() -> Self {
        Self {
            objects: vec![Vec::new(), Vec::new()],
            ..Self::default()
        }
    }

    fn object(&mut self, body: impl Into<Vec<u8>>) -> usize {
        self.objects.push(body.into());
        self.objects.len()
    }

    fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        self.object(body)
    }

    fn jpeg(&mut self, data: &[u8]) -> usize {
        self.stream(
            "/Type /XObject /Subtype /Image /Width 60 /Height 80 /BitsPerComponent 8 \
             /ColorSpace /DeviceRGB /Filter /DCTDecode",
            data,
        )
    }

    /// Uma página de 60 x 80 com o conteúdo e os XObjects dados.
    fn page(&mut self, content: &str, objects: &[(&str, usize)], extra: &str) -> usize {
        let content = self.stream("", content.as_bytes());
        let objects: String = objects
            .iter()
            .map(|(name, id)| format!("/{name} {id} 0 R "))
            .collect();
        let page = self.object(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 60 80] /Contents {content} 0 R \
             /Resources << /XObject << {objects}>> >> {extra} >>"
        ));
        self.pages.push(page);
        page
    }

    /// Uma página que é só a imagem.
    fn scan(&mut self, image: usize) -> usize {
        self.page("q 60 0 0 80 0 0 cm /Im Do Q", &[("Im", image)], "")
    }

    fn save(mut self, path: &Path) -> PathBuf {
        let kids: String = self.pages.iter().map(|p| format!("{p} 0 R ")).collect();
        let count = self.pages.len();
        self.objects[0] = format!("<< /Type /Catalog /Pages 2 0 R {} >>", self.catalog).into();
        self.objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>").into();
        let mut data = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in self.objects.iter().enumerate() {
            offsets.push(data.len());
            data.extend(format!("{} 0 obj\n", index + 1).bytes());
            data.extend_from_slice(body);
            data.extend_from_slice(b"\nendobj\n");
        }
        let table = data.len();
        let size = self.objects.len() + 1;
        data.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").bytes());
        for offset in offsets {
            data.extend(format!("{offset:010} 00000 n \n").bytes());
        }
        let info = self
            .info
            .map_or(String::new(), |i| format!("/Info {i} 0 R"));
        data.extend(
            format!("trailer\n<< /Size {size} /Root 1 0 R {info} >>\nstartxref\n{table}\n%%EOF")
                .bytes(),
        );
        std::fs::write(path, data).unwrap();
        path.to_path_buf()
    }
}

/// Um PDF com uma página para cada JPEG.
fn scanned(sandbox: &Sandbox, name: &str, shades: &[u8]) -> PathBuf {
    let mut pdf = Pdf::new();
    for &shade in shades {
        let image = pdf.jpeg(&jpeg(shade));
        pdf.scan(image);
    }
    pdf.save(&sandbox.dir.path().join(name))
}

fn page(shade: u8) -> Vec<u8> {
    without_density(&jpeg(shade))
}

fn book(events: &[Event]) -> support::Book {
    match events.iter().find_map(|e| match e {
        Event::Completed { book, .. } => Some(book),
        _ => None,
    }) {
        Some(book) => read_mobi(book),
        None => panic!("esperava um Livro, veio {events:?}"),
    }
}

fn failure(events: &[Event]) -> Error {
    match events.iter().find_map(|e| match e {
        Event::Failed { error, .. } => Some(error.clone()),
        _ => None,
    }) {
        Some(error) => error,
        None => panic!("esperava uma falha, veio {events:?}"),
    }
}

/// Os tons de cada Página, para imagens que não são o JPEG original.
fn decoded(data: &[u8]) -> RgbImage {
    image::load(Cursor::new(data), image::guess_format(data).unwrap())
        .unwrap()
        .into_rgb8()
}

fn near(image: &RgbImage, x: u32, y: u32, expected: u8) -> bool {
    image.get_pixel(x, y)[0].abs_diff(expected) < 12
}

#[test]
fn the_jpegs_come_out_untouched_and_in_page_order() {
    let sandbox = Sandbox::original();
    let source = scanned(
        &sandbox,
        "Obra.pdf",
        &[10, 90, 200, 30, 40, 50, 60, 70, 80, 100, 110],
    );
    let before = std::fs::read(&source).unwrap();

    let pages = book(&sandbox.convert(&source)).pages;

    let expected: Vec<_> = [10, 90, 200, 30, 40, 50, 60, 70, 80, 100, 110]
        .into_iter()
        .map(page)
        .collect();
    assert_eq!(pages, expected);
    assert_eq!(std::fs::read(&source).unwrap(), before);
}

#[test]
fn a_pdf_is_recognized_whatever_its_name_says() {
    let sandbox = Sandbox::original();
    let source = scanned(&sandbox, "Obra.cbz", &[10]);

    assert_eq!(book(&sandbox.convert(&source)).pages, [page(10)]);
}

#[test]
fn pixels_stored_without_jpeg_keep_their_values() {
    let sandbox = Sandbox::original();
    let mut pdf = Pdf::new();
    // Cinza comprimido com Flate, metade escura e metade clara.
    let raw: Vec<u8> = (0..80)
        .flat_map(|y| [if y < 40 { 20 } else { 230 }; 60])
        .collect();
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(&raw).unwrap();
    let gray = pdf.stream(
        "/Subtype /Image /Width 60 /Height 80 /BitsPerComponent 8 /ColorSpace /DeviceGray \
         /Filter /FlateDecode",
        &zlib.finish().unwrap(),
    );
    pdf.scan(gray);
    // Uma paleta de duas cores, um bit por ponto: 8 bytes por linha.
    let indexed = pdf.stream(
        "/Subtype /Image /Width 60 /Height 80 /BitsPerComponent 1 \
         /ColorSpace [/Indexed /DeviceRGB 1 <282828 C8C8C8>]",
        &[0xFF; 8 * 80],
    );
    pdf.scan(indexed);
    let source = pdf.save(&sandbox.dir.path().join("a.pdf"));

    let pages = book(&sandbox.convert(&source)).pages;

    let [gray, indexed] = &pages[..] else {
        panic!("esperava 2 Páginas, vieram {}", pages.len());
    };
    let (gray, indexed) = (decoded(gray), decoded(indexed));
    assert_eq!(gray.dimensions(), (60, 80));
    assert!(near(&gray, 30, 10, 20) && near(&gray, 30, 70, 230));
    assert!(near(&indexed, 30, 40, 200));
}

#[test]
fn a_black_and_white_scan_is_read() {
    let sandbox = Sandbox::original();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pdf/preto-e-branco.pdf");

    let pages = book(&sandbox.convert(&source)).pages;

    let image = decoded(&pages[0]);
    assert_eq!(image.dimensions(), (64, 80));
    assert!(near(&image, 20, 30, 0) && near(&image, 50, 70, 255));
}

#[test]
fn a_rotated_or_flipped_page_comes_out_as_it_is_shown() {
    let sandbox = Sandbox::original();
    // Metade de cima escura.
    let top_dark = RgbImage::from_fn(60, 80, |_, y| image::Rgb([if y < 40 { 0 } else { 255 }; 3]));
    let mut data = Cursor::new(Vec::new());
    top_dark.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    let mut pdf = Pdf::new();
    let image = pdf.jpeg(&data.into_inner());
    pdf.page("60 0 0 80 0 0 cm /Im Do", &[("Im", image)], "/Rotate 90");
    pdf.page("60 0 0 -80 0 80 cm /Im Do", &[("Im", image)], "");
    let source = pdf.save(&sandbox.dir.path().join("a.pdf"));
    let core = sandbox.core();
    add(&core, &[&source]);

    let shown = |name: &str| {
        let events = run(
            &core,
            Command::PreviewImage {
                id: 1,
                image: name.into(),
                session: 1,
            },
        );
        let [Event::Preview { original, .. }] = &events[..] else {
            panic!("esperava o preview, veio {events:?}");
        };
        use base64::Engine;
        decoded(
            &base64::engine::general_purpose::STANDARD
                .decode(original)
                .unwrap(),
        )
    };
    let rotated = shown("página 1");
    let flipped = shown("página 2");

    // Girada no sentido do relógio, o escuro vai para a direita.
    assert_eq!(rotated.dimensions(), (80, 60));
    assert!(near(&rotated, 70, 30, 0) && near(&rotated, 10, 30, 255));
    assert_eq!(flipped.dimensions(), (60, 80));
    assert!(near(&flipped, 30, 10, 255) && near(&flipped, 30, 70, 0));
}

#[test]
fn hidden_ocr_text_and_a_background_under_the_scan_are_accepted() {
    let sandbox = Sandbox::original();
    let mut pdf = Pdf::new();
    let image = pdf.jpeg(&jpeg(10));
    pdf.page(
        "0 0 60 80 re f q 60 0 0 80 0 0 cm /Im Do Q BT 3 Tr (texto) Tj ET",
        &[("Im", image)],
        "",
    );
    // A imagem dentro de um formulário, como alguns programas gravam.
    let form = pdf.stream(
        &format!(
            "/Subtype /Form /BBox [0 0 60 80] /Resources << /XObject << /Im {image} 0 R >> >>"
        ),
        b"60 0 0 80 0 0 cm /Im Do",
    );
    pdf.page("/Fm Do", &[("Fm", form)], "");
    let source = pdf.save(&sandbox.dir.path().join("a.pdf"));

    assert_eq!(book(&sandbox.convert(&source)).pages.len(), 2);
}

#[test]
fn a_page_that_is_not_an_image_refuses_the_whole_file() {
    let scan = "60 0 0 80 0 0 cm /Im Do";
    let cases = [
        ("só texto", "BT (Capítulo 1) Tj ET".to_string()),
        ("em branco", String::new()),
        ("texto por cima", format!("{scan} BT (legenda) Tj ET")),
        ("traço por cima", format!("{scan} 0 0 m 1 1 l S")),
        ("duas imagens", format!("{scan} /Im Do")),
        (
            "desenho ao lado",
            "0 0 60 80 re f 10 0 0 10 0 0 cm /Im Do".to_string(),
        ),
    ];
    for (what, content) in cases {
        let sandbox = Sandbox::new();
        let mut pdf = Pdf::new();
        let image = pdf.jpeg(&jpeg(10));
        pdf.scan(image);
        pdf.page(&content, &[("Im", image)], "");
        let source = pdf.save(&sandbox.dir.path().join("a.pdf"));

        let error = failure(&sandbox.convert(&source));

        assert_eq!(error, Error::PageNotImage { page: "2".into() }, "{what}");
    }
}

#[test]
fn a_pdf_with_a_password_or_restrictions_says_so() {
    for name in ["senha.pdf", "so-restricoes.pdf"] {
        let sandbox = Sandbox::new();
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/pdf")
            .join(name);

        let error = failure(&sandbox.convert(&source));

        assert_eq!(error, Error::PasswordProtected, "{name}");
    }
}

#[test]
fn a_broken_pdf_is_unreadable() {
    let sandbox = Sandbox::new();
    let source = sandbox.file("a.pdf", b"%PDF-1.7\nnada");

    let error = failure(&sandbox.convert(&source));

    assert!(matches!(error, Error::UnreadableSource { .. }), "{error:?}");
}

#[test]
fn bookmarks_become_chapters() {
    let sandbox = Sandbox::original();
    let mut pdf = Pdf::new();
    let pages: Vec<usize> = (0..4)
        .map(|i| {
            let image = pdf.jpeg(&jpeg(10 + 50 * i));
            pdf.scan(image)
        })
        .collect();
    // Reserva os números: os marcadores apontam uns para os outros.
    let base = pdf.objects.len() + 1;
    let (root, one, inside, two) = (base, base + 1, base + 2, base + 3);
    pdf.object(format!("<< /First {one} 0 R >>"));
    pdf.object(format!(
        "<< /Title (Um) /Parent {root} 0 R /Dest [{} 0 R /Fit] /First {inside} 0 R /Next {two} 0 R >>",
        pages[0]
    ));
    // Destino por ação e título em UTF-16.
    pdf.object(format!(
        "<< /Title <FEFF00450078007400720061> /A << /S /GoTo /D [{} 0 R /Fit] >> >>",
        pages[1]
    ));
    // Destino com nome.
    pdf.object("<< /Title (Dois) /Dest (cap2) >>".to_string());
    pdf.catalog = format!(
        "/Outlines {root} 0 R /Names << /Dests << /Names [(cap2) [{} 0 R /Fit]] >> >>",
        pages[2]
    );
    let source = pdf.save(&sandbox.dir.path().join("a.pdf"));

    let chapters = book(&sandbox.convert(&source)).chapters;

    let expected = [("Um", 0), ("Um / Extra", 1), ("Dois", 2)];
    assert_eq!(
        chapters,
        expected.map(|(name, page)| (name.to_string(), page))
    );
}

fn with_info(sandbox: &Sandbox, name: &str, info: &str) -> (String, String) {
    let mut pdf = Pdf::new();
    let image = pdf.jpeg(&jpeg(10));
    pdf.scan(image);
    pdf.info = Some(pdf.object(info.to_string()));
    let source = pdf.save(&sandbox.dir.path().join(name));
    let events = add(&sandbox.core(), &[&source]);
    let [Event::Added { info, .. }, ..] = &events[..] else {
        panic!("esperava o Livro na Fila, veio {events:?}");
    };
    (info.name.clone(), info.details.author.clone())
}

#[test]
fn title_and_author_come_from_the_file_when_it_has_them() {
    let sandbox = Sandbox::new();

    let filled = with_info(&sandbox, "scan.pdf", "<< /Title (Akira) /Author (Otomo) >>");
    let junk = with_info(
        &sandbox,
        "Berserk v02.pdf",
        "<< /Title (digitalizado.pdf) /Author (admin) >>",
    );

    assert_eq!(filled, ("Akira".into(), "Otomo".into()));
    assert_eq!(junk, ("Berserk v02".into(), String::new()));
}

#[test]
fn pdfs_in_a_folder_give_one_book_each_and_can_be_joined() {
    let sandbox = Sandbox::original();
    std::fs::create_dir(sandbox.dir.path().join("obra")).unwrap();
    scanned(&sandbox, "obra/c1.pdf", &[10]);
    scanned(&sandbox, "obra/c2.pdf", &[90]);
    let core = sandbox.core();

    let added = add(&core, &[&sandbox.dir.path().join("obra")]);
    run(&core, Command::Join { ids: vec![1, 2] });
    let events = support::convert_queue(&core);

    assert_eq!(
        added
            .iter()
            .filter(|e| matches!(e, Event::Added { .. }))
            .count(),
        2
    );
    assert_eq!(book(&events).pages, [page(10), page(90)]);
}

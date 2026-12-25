//! Fontes geradas na hora e leitores de Livros independentes de quem os grava.
#![allow(dead_code)] // Cada arquivo de teste usa uma parte daqui.

use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
use std::{
    fs::File,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use image::{ImageFormat, Rgb, RgbImage};
use tanko_core::{Choice, Command, Core, Details, Event, Folders, Format, Info};
use tempfile::TempDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// Os dados de um Livro que só tem título.
pub fn info(title: &str) -> Info {
    Info {
        details: Details {
            title: title.into(),
            ..Details::default()
        },
        name: title.into(),
        cover: None,
        own_cover: None,
        web_cover: None,
        parts: Vec::new(),
    }
}

pub fn run(core: &Core, command: Command) -> Vec<Event> {
    let mut events = Vec::new();
    core.execute(command, |e| events.push(e));
    events
}

pub fn add(core: &Core, sources: &[&Path]) -> Vec<Event> {
    let sources = sources.iter().map(|s| s.to_path_buf()).collect();
    run(
        core,
        Command::Add {
            sources,
            join: false,
        },
    )
}

pub fn convert_queue(core: &Core) -> Vec<Event> {
    run(
        core,
        Command::ConvertQueue {
            format: Format::default(),
        },
    )
}

/// Converte a Fila respondendo a cada conflito com `(escolha, aplicar a todos)`.
pub fn convert_answering(
    core: &Core,
    mut answer: impl FnMut(&Path) -> (Choice, bool),
) -> Vec<Event> {
    let mut events = Vec::new();
    let convert = Command::ConvertQueue {
        format: Format::default(),
    };
    core.execute(convert, |event| {
        if let Event::Conflict { id, book } = &event {
            let (choice, apply_to_all) = answer(book);
            core.execute(
                Command::ResolveConflict {
                    id: *id,
                    choice,
                    apply_to_all,
                },
                |_| {},
            );
        }
        events.push(event);
    });
    events
}

/// Uma imagem lisa, com um tom que a identifica.
pub fn image(shade: u8, width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, Rgb([shade, shade, shade]));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, format).unwrap();
    data.into_inner()
}

pub fn jpeg(shade: u8) -> Vec<u8> {
    image(shade, 60, 80, ImageFormat::Jpeg)
}

pub struct Sandbox {
    pub dir: TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn books(&self) -> PathBuf {
        self.dir.path().join("livros")
    }

    pub fn work(&self) -> PathBuf {
        self.dir.path().join("trabalho")
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("dados")
    }

    pub fn cbz(&self, name: &str, entries: &[(&str, Vec<u8>)]) -> PathBuf {
        let path = self.dir.path().join(name);
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for (entry, data) in entries {
            zip.start_file(*entry, SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    /// Um 7z, em um bloco só (sólido, o comum) ou um bloco por arquivo.
    pub fn seven_z(&self, name: &str, entries: &[(&str, Vec<u8>)], solid: bool) -> PathBuf {
        let path = self.dir.path().join(name);
        let mut writer = ArchiveWriter::new(File::create(&path).unwrap()).unwrap();
        let entry = |name: &str| ArchiveEntry::new_file(name);
        if solid {
            let (list, data) = entries
                .iter()
                .map(|(name, data)| (entry(name), SourceReader::new(data.as_slice())))
                .unzip();
            writer.push_archive_entries::<&[u8]>(list, data).unwrap();
        } else {
            for (name, data) in entries {
                writer
                    .push_archive_entry(entry(name), Some(data.as_slice()))
                    .unwrap();
            }
        }
        writer.finish().unwrap();
        path
    }

    /// Um ZIP com a entrada marcada como protegida por senha.
    pub fn locked_zip(&self, name: &str, entry: &str, data: &[u8]) -> PathBuf {
        let path = self.cbz(name, &[(entry, data.to_vec())]);
        let mut zip = std::fs::read(&path).unwrap();
        // Bit 0 das opções, no cabeçalho local e no do diretório central.
        for i in 0..zip.len() - 4 {
            match &zip[i..i + 4] {
                b"PK\x03\x04" => zip[i + 6] |= 1,
                b"PK\x01\x02" => zip[i + 8] |= 1,
                _ => {}
            }
        }
        std::fs::write(&path, zip).unwrap();
        path
    }

    /// Um núcleo novo, como o de quem acabou de abrir o app. Converte um Livro
    /// de cada vez, para os eventos saírem em ordem em qualquer máquina; o
    /// paralelo é testado em `parallel.rs`.
    pub fn core(&self) -> Core {
        Core::new(Folders {
            books: self.books(),
            work: self.work(),
            data: self.data(),
        })
        .with_parallel_books(1)
    }

    /// Cada chamada usa um núcleo novo, como o app ao ser reaberto.
    pub fn execute(&self, command: Command) -> Vec<Event> {
        run(&self.core(), command)
    }

    /// Converte uma Fonte sozinha, no Formato padrão.
    pub fn convert(&self, source: &Path) -> Vec<Event> {
        self.convert_to(source, Format::default())
    }

    /// Converte uma Fonte sozinha e devolve os eventos da conversão.
    pub fn convert_to(&self, source: &Path, format: Format) -> Vec<Event> {
        let core = self.core();
        add(&core, &[source]);
        run(&core, Command::ConvertQueue { format })
    }

    /// Põe na Fila o que foi solto em um mesmo gesto e converte no Formato padrão.
    pub fn convert_together(&self, paths: &[&Path]) -> Vec<Event> {
        let core = self.core();
        add(&core, paths);
        convert_queue(&core)
    }

    pub fn select(&self, profile: &str) -> Vec<Event> {
        self.execute(Command::SelectProfile { id: profile.into() })
    }

    /// Um ambiente em que as imagens entram como são.
    pub fn original() -> Self {
        let sandbox = Self::new();
        sandbox.select("original");
        sandbox
    }

    /// Grava um arquivo solto, criando as pastas do caminho.
    pub fn file(&self, name: &str, data: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path
    }

    pub fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }
}

/// O conversor reescreve a densidade (DPI) no cabeçalho JFIF; o resto do
/// arquivo tem de ser o mesmo.
pub fn without_density(jpeg: &[u8]) -> Vec<u8> {
    let mut data = jpeg.to_vec();
    if data.get(6..11) == Some(b"JFIF\0") {
        data[13..18].fill(0);
    }
    data
}

fn be16(d: &[u8], at: usize) -> usize {
    u16::from_be_bytes(d[at..at + 2].try_into().unwrap()) as usize
}

fn be32(d: &[u8], at: usize) -> usize {
    u32::from_be_bytes(d[at..at + 4].try_into().unwrap()) as usize
}

fn exth(record0: &[u8], wanted: usize) -> Option<&[u8]> {
    let start = 16 + be32(record0, 20);
    assert_eq!(&record0[start..start + 4], b"EXTH");
    let mut at = start + 12;
    for _ in 0..be32(record0, start + 8) {
        let (kind, len) = (be32(record0, at), be32(record0, at + 4));
        if kind == wanted {
            return Some(&record0[at + 8..at + len]);
        }
        at += len;
    }
    None
}

fn palmdoc(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let c = data[i];
        i += 1;
        match c {
            1..=8 => {
                out.extend_from_slice(&data[i..i + c as usize]);
                i += c as usize;
            }
            0 | 9..=0x7f => out.push(c),
            0x80..=0xbf => {
                let pair = (usize::from(c) << 8) | usize::from(data[i]);
                i += 1;
                let (distance, length) = ((pair >> 3) & 0x7ff, (pair & 7) + 3);
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
            _ => out.extend_from_slice(&[b' ', c ^ 0x80]),
        }
    }
    out
}

/// Tira os dados extras que o formato anexa ao fim de cada registro de texto.
fn trim(mut record: &[u8], flags: usize) -> &[u8] {
    for bit in (1..16).rev() {
        if flags & (1 << bit) != 0 {
            let mut size = 0;
            for byte in &record[record.len().saturating_sub(4)..] {
                if byte & 0x80 != 0 {
                    size = 0;
                }
                size = (size << 7) | usize::from(byte & 0x7f);
            }
            record = &record[..record.len() - size];
        }
    }
    if flags & 1 != 0 {
        let size = usize::from(record[record.len() - 1] & 3) + 1;
        record = &record[..record.len() - size];
    }
    record
}

/// O que se lê de um Livro: metadados e as imagens na ordem de leitura.
pub struct Book {
    pub title: String,
    pub author: String,
    pub fixed_layout: bool,
    pub page_progression: String,
    pub cover: Vec<u8>,
    pub pages: Vec<Vec<u8>>,
    /// Capítulos do índice: nome e Página (a partir de 0) onde começam.
    pub chapters: Vec<(String, usize)>,
}

pub fn read_mobi(path: &Path) -> Book {
    read_kindle(path, false)
}

pub fn read_azw3(path: &Path) -> Book {
    read_kindle(path, true)
}

/// Um MOBI duplo começa pela parte antiga e aponta para a KF8; um AZW3 é só a KF8.
fn read_kindle(path: &Path, kf8_only: bool) -> Book {
    let data = std::fs::read(path).unwrap();
    assert_eq!(&data[60..68], b"BOOKMOBI");
    let count = be16(&data, 76);
    let offsets: Vec<usize> = (0..count)
        .map(|i| be32(&data, 78 + i * 8))
        .chain([data.len()])
        .collect();
    let records: Vec<&[u8]> = offsets.windows(2).map(|w| &data[w[0]..w[1]]).collect();

    let first = records[0];
    let first_image = be32(first, 108);
    let boundary = if kf8_only {
        assert!(exth(first, 121).is_none(), "AZW3 com parte antiga");
        0
    } else {
        assert!(be32(first, 36) < 8, "MOBI sem a parte antiga");
        be32(exth(first, 121).expect("MOBI sem a parte KF8"), 0)
    };
    let kf8 = records[boundary];
    assert_eq!(be32(kf8, 36), 8, "a parte moderna não é KF8");

    let flags = be16(kf8, 242);
    let mut text = Vec::new();
    for record in &records[boundary + 1..boundary + 1 + be16(kf8, 8)] {
        let record = trim(record, flags);
        match be16(kf8, 0) {
            1 => text.extend_from_slice(record),
            2 => text.extend(palmdoc(record)),
            other => panic!("compressão inesperada: {other}"),
        }
    }
    let text = String::from_utf8_lossy(&text);
    let pages = text
        .split("kindle:embed:")
        .skip(1)
        .map(|rest| {
            let index = usize::from_str_radix(&rest[..4], 32).unwrap();
            without_density(records[first_image + index - 1])
        })
        .collect();

    let string = |kind| String::from_utf8(exth(kf8, kind).unwrap().to_vec()).unwrap();
    Book {
        title: {
            let (at, len) = (be32(kf8, 84), be32(kf8, 88));
            String::from_utf8(kf8[at..at + len].to_vec()).unwrap()
        },
        author: string(100),
        fixed_layout: string(122) == "true",
        page_progression: string(527),
        cover: without_density(records[first_image + be32(exth(kf8, 201).unwrap(), 0)]),
        pages,
        chapters: index(&records[boundary..]),
    }
}

/// Os valores de um atributo, na ordem em que aparecem.
fn attributes<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    xml.split(&format!(" {name}=\""))
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}

fn entry(zip: &mut ZipArchive<File>, name: &str) -> Vec<u8> {
    let mut data = Vec::new();
    zip.by_name(name)
        .unwrap_or_else(|_| panic!("o EPUB não tem {name}"))
        .read_to_end(&mut data)
        .unwrap();
    data
}

pub fn read_epub(path: &Path) -> Book {
    let mut zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
    assert_eq!(entry(&mut zip, "mimetype"), b"application/epub+zip");
    let text =
        |zip: &mut ZipArchive<File>, name: &str| String::from_utf8(entry(zip, name)).unwrap();
    let opf = text(&mut zip, "OEBPS/content.opf");

    let items: Vec<&str> = opf.split("<item ").skip(1).collect();
    let item = |id: &str| {
        let found = items
            .iter()
            .find(|i| i.starts_with(&format!("id=\"{id}\"")));
        attributes(found.expect("item fora do manifesto"), "href")[0]
    };
    let pages = attributes(&opf, "idref")
        .into_iter()
        .map(|id| {
            let xhtml = text(&mut zip, &format!("OEBPS/{}", item(id)));
            entry(&mut zip, &format!("OEBPS/{}", attributes(&xhtml, "src")[0]))
        })
        .collect();
    let cover = items
        .iter()
        .find(|i| i.contains("properties=\"cover-image\""))
        .expect("EPUB sem Capa");
    let cover = entry(&mut zip, &format!("OEBPS/{}", attributes(cover, "href")[0]));
    let nav = text(&mut zip, "OEBPS/nav.xhtml");

    let between = |start: &str, end: &str| {
        let rest = opf.split(start).nth(1).unwrap();
        rest.split(end).next().unwrap().to_string()
    };
    Book {
        title: between("<dc:title>", "</dc:title>").replace("&amp;", "&"),
        author: between("<dc:creator>", "</dc:creator>").replace("&amp;", "&"),
        fixed_layout: between("\"rendition:layout\">", "<") == "pre-paginated",
        page_progression: attributes(&opf, "page-progression-direction")[0].into(),
        cover,
        pages,
        chapters: epub_chapters(&mut zip, &opf, &nav),
    }
}

/// Os Capítulos do índice do EPUB, cada um com a Página para onde aponta.
fn epub_chapters(zip: &mut ZipArchive<File>, opf: &str, nav: &str) -> Vec<(String, usize)> {
    assert!(nav.contains("epub:type=\"toc\""), "EPUB sem índice");
    let spine: Vec<String> = attributes(opf, "idref")
        .into_iter()
        .map(|id| format!("{id}.xhtml"))
        .collect();
    assert!(
        spine
            .iter()
            .all(|page| zip.index_for_name(&format!("OEBPS/{page}")).is_some())
    );
    nav.split("<a href=\"")
        .skip(1)
        .map(|link| {
            let (target, rest) = link.split_once("\">").unwrap();
            let label = rest.split("</a>").next().unwrap().replace("&amp;", "&");
            let page = spine.iter().position(|p| p == target);
            (label, page.expect("Capítulo fora do Livro"))
        })
        .collect()
}

/// Número de tamanho variável: o bit alto marca o último byte.
fn varint(data: &[u8], at: &mut usize) -> usize {
    let mut value = 0;
    loop {
        let byte = data[*at];
        *at += 1;
        value = (value << 7) | usize::from(byte & 0x7f);
        if byte & 0x80 != 0 {
            return value;
        }
    }
}

/// O índice (NCX) da parte KF8: nome e Página de destino, na ordem das Páginas.
fn index(kf8: &[&[u8]]) -> Vec<(String, usize)> {
    let first = be32(kf8[0], 244);
    let primary = kf8[first];
    let tagx = &primary[be32(primary, 4)..];
    assert_eq!(&tagx[..4], b"TAGX");
    let control_bytes = be32(tagx, 8);
    // (etiqueta, valores por ocorrência, máscara) de cada campo de uma entrada.
    let tags: Vec<[u8; 4]> = tagx[12..be32(tagx, 4)]
        .chunks(4)
        .map(|c| c.try_into().unwrap())
        .collect();
    let data_records = be32(primary, 24);
    let labels = kf8[first + 1 + data_records];

    let mut entries = Vec::new();
    for record in &kf8[first + 1..first + 1 + data_records] {
        let idxt = be32(record, 20);
        for n in 0..be32(record, 24) {
            let mut at = be16(record, idxt + 4 + n * 2);
            at += 1 + usize::from(record[at]);
            let control = &record[at..at + control_bytes];
            at += control_bytes;
            let (mut byte, mut present) = (0, Vec::new());
            for &[tag, per_entry, mask, end] in &tags {
                if end == 1 {
                    byte += 1;
                    continue;
                }
                let bits = control[byte] & mask;
                if bits != 0 {
                    let count = usize::from(bits >> mask.trailing_zeros());
                    present.push((tag, usize::from(per_entry) * count));
                }
            }
            let (mut label, mut page) = (None, None);
            for (tag, count) in present {
                let values: Vec<usize> = (0..count).map(|_| varint(record, &mut at)).collect();
                match tag {
                    3 => {
                        let mut at = values[0];
                        let len = varint(labels, &mut at);
                        label = Some(String::from_utf8(labels[at..at + len].to_vec()).unwrap());
                    }
                    // Cada Página é um fragmento, então o número dele é o dela.
                    6 => page = Some(values[0]),
                    _ => {}
                }
            }
            entries.push((label.unwrap(), page.unwrap()));
        }
    }
    entries.sort_by_key(|e| e.1);
    entries
}

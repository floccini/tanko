//! Fontes geradas na hora e um leitor de MOBI independente do conversor.
#![allow(dead_code)] // Cada arquivo de teste usa uma parte daqui.

use std::{
    fs::File,
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use image::{ImageFormat, Rgb, RgbImage};
use tanko_core::{Choice, Command, Core, Event, Folders};
use tempfile::TempDir;
use zip::{ZipWriter, write::SimpleFileOptions};

pub fn run(core: &Core, command: Command) -> Vec<Event> {
    let mut events = Vec::new();
    core.execute(command, |e| events.push(e));
    events
}

pub fn add(core: &Core, sources: &[&Path]) -> Vec<Event> {
    let sources = sources.iter().map(|s| s.to_path_buf()).collect();
    run(core, Command::Add { sources })
}

pub fn convert_queue(core: &Core) -> Vec<Event> {
    run(core, Command::ConvertQueue)
}

/// Converte a Fila respondendo a cada conflito com `(escolha, aplicar a todos)`.
pub fn convert_answering(
    core: &Core,
    mut answer: impl FnMut(&Path) -> (Choice, bool),
) -> Vec<Event> {
    let mut events = Vec::new();
    core.execute(Command::ConvertQueue, |event| {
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

    pub fn core(&self) -> Core {
        Core::new(Folders {
            books: self.books(),
            work: self.work(),
            data: self.data(),
        })
    }

    /// Converte uma Fonte sozinha e devolve os eventos da conversão.
    pub fn convert(&self, source: &Path) -> Vec<Event> {
        let core = self.core();
        add(&core, &[source]);
        convert_queue(&core)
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

/// O que se lê de um MOBI duplo: metadados e as imagens na ordem de leitura.
pub struct Mobi {
    pub title: String,
    pub fixed_layout: bool,
    pub page_progression: String,
    pub cover: Vec<u8>,
    pub pages: Vec<Vec<u8>>,
}

pub fn read_mobi(path: &Path) -> Mobi {
    let data = std::fs::read(path).unwrap();
    assert_eq!(&data[60..68], b"BOOKMOBI");
    let count = be16(&data, 76);
    let offsets: Vec<usize> = (0..count)
        .map(|i| be32(&data, 78 + i * 8))
        .chain([data.len()])
        .collect();
    let records: Vec<&[u8]> = offsets.windows(2).map(|w| &data[w[0]..w[1]]).collect();

    let old = records[0];
    let first_image = be32(old, 108);
    let boundary = be32(exth(old, 121).expect("MOBI sem a parte KF8"), 0);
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
    Mobi {
        title: {
            let (at, len) = (be32(kf8, 84), be32(kf8, 88));
            String::from_utf8(kf8[at..at + len].to_vec()).unwrap()
        },
        fixed_layout: string(122) == "true",
        page_progression: string(527),
        cover: without_density(records[first_image + be32(exth(kf8, 201).unwrap(), 0)]),
        pages,
    }
}

//! Leitura da Fonte. Ela é aberta só para leitura e nada é extraído com os
//! nomes internos, então nenhum caminho do arquivo chega ao disco.

use std::{
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

use zip::{ZipArchive, result::ZipError};

use crate::{Error, natural};

/// Teto por imagem descompactada, contra arquivos feitos para esgotar a memória.
const MAX_IMAGE_BYTES: u64 = 200 * 1024 * 1024;

pub struct Cbz {
    zip: ZipArchive<BufReader<File>>,
    /// Imagens em ordem de leitura.
    images: Vec<(usize, String)>,
}

enum Kind {
    Image,
    UnsupportedImage,
    Other,
}

fn kind(name: &str) -> Kind {
    let parts: Vec<&str> = name.split(['/', '\\']).collect();
    // Lixo do sistema: metadados do macOS e arquivos ocultos.
    if parts
        .iter()
        .any(|p| *p == "__MACOSX" || (p.starts_with('.') && *p != "." && *p != ".."))
    {
        return Kind::Other;
    }
    let extension = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("jpg" | "jpeg" | "png" | "webp") => Kind::Image,
        // Ignorar em silêncio perderia Páginas.
        Some("gif" | "bmp" | "tif" | "tiff" | "avif" | "jxl") => Kind::UnsupportedImage,
        _ => Kind::Other,
    }
}

impl Cbz {
    pub fn open(path: &Path) -> Result<Self, Error> {
        if !path.exists() {
            return Err(Error::SourceNotFound);
        }
        let is_cbz = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cbz"));
        if !is_cbz || !path.is_file() {
            return Err(Error::UnsupportedSource);
        }
        let file = File::open(path).map_err(Error::unreadable)?;
        let mut zip = ZipArchive::new(BufReader::new(file)).map_err(Error::unreadable)?;

        let mut images = Vec::new();
        for index in 0..zip.len() {
            let entry = zip.by_index_raw(index).map_err(Error::unreadable)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().map_err(Error::unreadable)?.into_owned();
            match kind(&name) {
                Kind::Image if entry.encrypted() => return Err(Error::PasswordProtected),
                Kind::Image => images.push((index, name)),
                Kind::UnsupportedImage => return Err(Error::UnsupportedImage { name }),
                Kind::Other => {}
            }
        }
        if images.is_empty() {
            return Err(Error::NoImages);
        }
        images.sort_by(|a, b| natural::compare_paths(&a.1, &b.1));
        Ok(Self { zip, images })
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Nome e bytes da imagem na posição `page` da ordem de leitura.
    pub fn read(&mut self, page: usize) -> Result<(String, Vec<u8>), Error> {
        let (index, name) = self.images[page].clone();
        let corrupt = || Error::CorruptImage { name: name.clone() };
        let entry = self.zip.by_index(index).map_err(|error| match error {
            ZipError::Io(error) => Error::unreadable(error),
            _ => corrupt(),
        })?;
        let mut data = Vec::new();
        entry
            .take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut data)
            .map_err(|_| corrupt())?;
        if data.len() as u64 > MAX_IMAGE_BYTES {
            return Err(corrupt());
        }
        Ok((name, data))
    }
}

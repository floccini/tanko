//! De uma Fonte a um Livro gravado.

use std::{
    collections::HashSet,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::{BufWriter, Cursor},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use image::{ImageFormat, ImageReader, codecs::jpeg::JpegEncoder};

use crate::{
    Error, Folders, Format,
    converter::Converter,
    epub::EpubWriter,
    source::{Pages, Source},
};

const JPEG_QUALITY: u8 = 92;

/// Pasta temporária de um Livro, apagada ao sair de escopo.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(root: &Path) -> Result<Self, Error> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = root.join(format!("job-{}-{nanos}-{next}", std::process::id()));
        fs::create_dir_all(&dir).map_err(Error::write)?;
        Ok(Self(dir))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Se o JPEG chega até o marcador de fim. Percorre os segmentos, porque uma
/// miniatura embutida tem o seu próprio marcador de fim.
fn jpeg_is_complete(data: &[u8]) -> bool {
    let mut at = 2; // depois do marcador de início
    while let Some(&[first, marker]) = data.get(at..at + 2) {
        match (first, marker) {
            (0xff, 0xd9) => return true,
            // Dado comprimido, preenchimento e marcadores sem tamanho.
            (0xff, 0x00 | 0x01 | 0xd0..=0xd8) => at += 2,
            (0xff, 0xff) => at += 1,
            (0xff, _) => match data.get(at + 2..at + 4) {
                Some(&[high, low]) => at += 2 + usize::from(u16::from_be_bytes([high, low])),
                _ => return false,
            },
            _ => at += 1,
        }
    }
    false
}

/// Devolve o JPEG da Página e o seu tamanho. JPEG entra intacto; os outros
/// tipos são convertidos. A imagem é decodificada inteira para que um arquivo
/// corrompido não vire um Livro quebrado.
fn to_jpeg(name: &str, data: Vec<u8>) -> Result<(Vec<u8>, u32, u32), Error> {
    let corrupt = || Error::corrupt(name);
    let reader = ImageReader::new(Cursor::new(&data))
        .with_guessed_format()
        .map_err(|_| corrupt())?;
    let format = reader.format();
    // O decodificador completa em silêncio um JPEG cortado no meio.
    if format == Some(ImageFormat::Jpeg) && !jpeg_is_complete(&data) {
        return Err(corrupt());
    }
    let image = reader.decode().map_err(|_| corrupt())?;
    let (width, height) = (image.width(), image.height());
    if format == Some(ImageFormat::Jpeg) {
        return Ok((data, width, height));
    }
    // JPEG não tem transparência: o que era transparente fica branco.
    let rgb = if image.color().has_alpha() {
        let mut rgba = image.to_rgba8();
        for pixel in rgba.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for channel in 0..3 {
                pixel[channel] =
                    ((u16::from(pixel[channel]) * alpha + 255 * (255 - alpha)) / 255) as u8;
            }
        }
        image::DynamicImage::ImageRgba8(rgba).to_rgb8().into()
    } else if image.color().has_color() {
        image::DynamicImage::from(image.to_rgb8())
    } else {
        image::DynamicImage::from(image.to_luma8())
    };
    let mut jpeg = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY))
        .map_err(|_| corrupt())?;
    Ok((jpeg, width, height))
}

/// Primeiro nome livre: "Título.mobi", "Título (2).mobi"... Nada é sobrescrito;
/// a escolha do usuário em caso de conflito é da issue #15.
fn free_path(dir: &Path, title: &str, extension: &str) -> PathBuf {
    let mut path = dir.join(format!("{title}.{extension}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{title} ({n}).{extension}"));
        n += 1;
    }
    path
}

/// Grava como temporário na própria pasta de destino e renomeia só no fim.
fn publish(built: &Path, dir: &Path, title: &str, extension: &str) -> Result<PathBuf, Error> {
    fs::create_dir_all(dir).map_err(Error::write)?;
    let partial = dir.join(format!("{title}.{extension}.tmp"));
    let path = free_path(dir, title, extension);
    let result = fs::copy(built, &partial).and_then(|_| fs::rename(&partial, &path));
    if let Err(error) = result {
        let _ = fs::remove_file(&partial);
        return Err(Error::write(error));
    }
    Ok(path)
}

/// Um Livro gravado.
pub struct Made {
    pub path: PathBuf,
    /// Imagens que ficaram de fora, em ordem de leitura.
    pub missing: Vec<String>,
}

/// Com `skip_corrupt`, o Livro sai sem as imagens que não puderam ser lidas;
/// sem ele, qualquer uma delas impede o Livro.
pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    source: &Source,
    format: Format,
    skip_corrupt: bool,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<Made, Error> {
    let mut pages = Pages::open(source)?;
    let title = source.title();

    let work = WorkDir::new(&folders.work)?;
    let epub_path = work.0.join("livro.epub");
    let mut epub = EpubWriter::new(BufWriter::new(
        File::create(&epub_path).map_err(Error::write)?,
    ))?;
    // Um passo por Página e um para gravar o Livro.
    let total = pages.len() + 1;
    let mut hash = DefaultHasher::new();
    title.hash(&mut hash);
    // Segue até o fim para o usuário saber de todas as imagens de uma vez.
    let mut missing = Vec::new();
    let mut chapters = HashSet::new();
    for page in 0..pages.len() {
        match pages
            .read(page)
            .and_then(|(name, data)| to_jpeg(&name, data))
        {
            Ok((jpeg, width, height)) => {
                // Só aqui, para o Capítulo apontar para uma Página que existe.
                if let Some(chapter) = pages.chapter(page)
                    && chapters.insert(chapter.clone())
                {
                    chapter.hash(&mut hash);
                    epub.chapter(&chapter);
                }
                jpeg.hash(&mut hash);
                epub.page(&jpeg, width, height)?;
            }
            Err(Error::CorruptImages { names }) => missing.extend(names),
            Err(error) => return Err(error),
        }
        on_progress(page + 1, total);
    }
    if missing.len() == pages.len() {
        return Err(Error::NoReadableImages { names: missing });
    }
    if !skip_corrupt && !missing.is_empty() {
        return Err(Error::CorruptImages { names: missing });
    }
    epub.finish(&title, &format!("urn:tanko:{:016x}", hash.finish()))?;

    // O EPUB é o próprio Livro; os outros Formatos saem dele.
    let built = if format == Format::Epub {
        epub_path
    } else {
        let built = work.0.join(format!("livro.{}", format.extension()));
        converter.convert(&epub_path, &built, format == Format::Azw3)?;
        built
    };
    let path = publish(&built, &folders.books, &title, format.extension())?;
    on_progress(total, total);
    Ok(Made { path, missing })
}

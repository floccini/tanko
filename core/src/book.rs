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
    Choice, Error, Folders, Format,
    converter::Converter,
    destination::{self, Destination},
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

/// Devolve o JPEG da Página e o seu tamanho. JPEG entra intacto; os outros
/// tipos são convertidos. A imagem é decodificada inteira para que um arquivo
/// corrompido não vire um Livro quebrado.
fn to_jpeg(name: &str, data: Vec<u8>) -> Result<(Vec<u8>, u32, u32), Error> {
    let corrupt = || Error::CorruptImage {
        name: name.to_string(),
    };
    let reader = ImageReader::new(Cursor::new(&data))
        .with_guessed_format()
        .map_err(|_| corrupt())?;
    let format = reader.format();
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

pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    destination: &Destination,
    source: &Source,
    format: Format,
    on_progress: &mut dyn FnMut(usize, usize),
    ask: &mut dyn FnMut(&Path) -> Choice,
) -> Result<Option<PathBuf>, Error> {
    let mut pages = Pages::open(source)?;
    let title = source.title();

    // Pergunta antes de converter, para "pular" não custar a conversão.
    destination.prepare()?;
    let name = destination::file_name(&title);
    let target = destination
        .dir
        .join(format!("{name}.{}", format.extension()));
    let choice = target.exists().then(|| ask(&target));
    if choice == Some(Choice::Skip) {
        return Ok(None);
    }

    let work = WorkDir::new(&folders.work)?;
    let epub_path = work.0.join("livro.epub");
    let mut epub = EpubWriter::new(BufWriter::new(
        File::create(&epub_path).map_err(Error::write)?,
    ))?;
    // Um passo por Página e um para gravar o Livro.
    let total = pages.len() + 1;
    let mut hash = DefaultHasher::new();
    title.hash(&mut hash);
    let mut chapters = HashSet::new();
    for page in 0..pages.len() {
        if let Some(chapter) = pages.chapter(page)
            && chapters.insert(chapter.clone())
        {
            chapter.hash(&mut hash);
            epub.chapter(&chapter);
        }
        let (name, data) = pages.read(page)?;
        let (jpeg, width, height) = to_jpeg(&name, data)?;
        jpeg.hash(&mut hash);
        epub.page(&jpeg, width, height)?;
        on_progress(page + 1, total);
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
    let path = destination.publish(&built, &name, format.extension(), choice, ask)?;
    if path.is_some() {
        on_progress(total, total);
    }
    Ok(path)
}

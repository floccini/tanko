//! Leitura da Fonte. Ela é aberta só para leitura e nada é extraído com os
//! nomes internos, então nenhum caminho do arquivo chega ao disco.

use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Seek},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use zip::{ZipArchive, result::ZipError};

use crate::{
    BookId, Details, Error, ebook, metadata, natural, pdf::PdfSource, rar::Rar, sevenz::SevenZ,
};

/// Teto por imagem descompactada, contra arquivos feitos para esgotar a memória.
const MAX_IMAGE_BYTES: u64 = 200 * 1024 * 1024;

/// O que o usuário entrega para virar um Livro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// Um CBZ, um ZIP, um EPUB, um 7z, um RAR, um PDF, uma pasta ou uma imagem.
    Path(PathBuf),
    /// Imagens soltas juntas em um mesmo gesto.
    Images(Vec<PathBuf>),
    /// Uma Junção: várias Fontes, na ordem de leitura, cada uma um Capítulo.
    /// Nunca contém outra Junção.
    Joined(Vec<Part>),
}

/// Uma Fonte reunida, com o que o Livro dela era antes: é o que permite
/// desfazer a Junção.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub id: BookId,
    pub source: Source,
    #[serde(flatten)]
    pub details: Details,
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub own_cover: Option<String>,
    #[serde(default)]
    pub web_cover: Option<String>,
}

impl Source {
    /// Separa em Fontes o que veio em um mesmo gesto (arraste ou seleção): as
    /// imagens soltas formam uma só, e cada arquivo ou pasta é a sua. O lixo do
    /// sistema que vier junto é ignorado.
    pub fn group(paths: Vec<PathBuf>) -> Vec<Source> {
        let mut sources = Vec::new();
        let mut images = Vec::new();
        let mut images_at = 0;
        let mut junk = Vec::new();
        for path in paths {
            let name = file_name(&path);
            if path.is_dir() {
                sources.push(Source::Path(path));
            } else if is_junk(&name) {
                junk.push(Source::Path(path));
            } else if matches!(kind(&name), Kind::Image | Kind::UnsupportedImage) {
                if images.is_empty() {
                    images_at = sources.len();
                }
                images.push(path);
            } else {
                sources.push(Source::Path(path));
            }
        }
        if !images.is_empty() {
            sources.insert(images_at, Source::Images(images));
        }
        // Só lixo: devolve para que a recusa seja explicada.
        if sources.is_empty() { junk } else { sources }
    }

    /// Uma pasta com CBZ, ZIP, EPUB, 7z, RAR ou PDF em qualquer nível guarda vários Livros: devolve
    /// uma Fonte para cada arquivo, uma para cada subpasta só de imagens e uma
    /// para as imagens soltas ao lado dos arquivos, em ordem natural. Qualquer
    /// outra Fonte volta como é.
    pub fn unpack(self) -> Vec<Source> {
        if let Source::Path(path) = &self
            && path.is_dir()
            // O que não der para listar é explicado na conversão.
            && let Ok(Folder::Shelf(sources)) = scan(path)
        {
            return sources;
        }
        vec![self]
    }

    /// O arquivo ou a pasta da Fonte; a primeira imagem, se são soltas.
    pub fn path(&self) -> &Path {
        match self {
            Source::Path(path) => path,
            // `group` nunca forma uma Fonte sem imagens.
            Source::Images(paths) => &paths[0],
            // Uma Junção tem ao menos duas Fontes.
            Source::Joined(parts) => parts[0].source.path(),
        }
    }

    /// Se tudo o que a Fonte reúne ainda está no lugar.
    pub fn exists(&self) -> bool {
        match self {
            Source::Path(path) => path.exists(),
            Source::Images(paths) => paths.iter().all(|path| path.exists()),
            Source::Joined(parts) => parts.iter().all(|part| part.source.exists()),
        }
    }

    /// Se a Fonte é `other` ou a reúne.
    pub fn includes(&self, other: &Source) -> bool {
        match self {
            Source::Joined(parts) => parts.iter().any(|part| part.source == *other),
            _ => self == other,
        }
    }

    /// O título do Livro, tirado do nome da Fonte. Várias imagens soltas levam
    /// o nome da pasta onde estão, e uma Junção, o que as Fontes têm em comum.
    pub fn title(&self) -> String {
        let name = |name: Option<&std::ffi::OsStr>| name.map(|n| n.to_string_lossy().into_owned());
        let title = match self {
            Source::Path(path) if path.is_dir() => name(path.file_name()),
            Source::Path(path) => name(path.file_stem()),
            Source::Images(paths) => {
                let parent = match paths.as_slice() {
                    [_] | [] => None,
                    [first, ..] => name(first.parent().and_then(Path::file_name)),
                };
                parent.or_else(|| name(paths.first().and_then(|p| p.file_stem())))
            }
            Source::Joined(parts) => Some(Details::joined(parts).title),
        };
        title.unwrap_or_else(|| "Livro".into())
    }
}

enum Kind {
    Image,
    UnsupportedImage,
    Other,
}

fn kind(name: &str) -> Kind {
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

/// Se o nome é de um pacote de imagens ou de um PDF.
fn is_archive(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str());
    matches!(
        extension.map(str::to_ascii_lowercase).as_deref(),
        Some("cbz" | "zip" | "epub" | "cb7" | "7z" | "cbr" | "rar" | "pdf")
    )
}

pub(crate) fn is_image_name(name: &str) -> bool {
    matches!(kind(name), Kind::Image)
}

/// Metadados do macOS e arquivos ocultos, dentro de um caminho da Fonte.
fn is_hidden(part: &str) -> bool {
    part == "__MACOSX" || part.starts_with('.')
}

/// Arquivos que acompanham imagens sem serem o conteúdo de ninguém.
fn is_junk(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    is_hidden(&name)
        || matches!(name.as_str(), "thumbs.db" | "desktop.ini")
        || [".txt", ".nfo", ".xml", ".url", ".sfv"]
            .iter()
            .any(|end| name.ends_with(end))
}

fn is_epub_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("epub"))
}

fn is_comic_info(name: &str) -> bool {
    let file = name.rsplit('/').next().unwrap_or(name);
    file.eq_ignore_ascii_case("ComicInfo.xml")
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// O que uma pasta guarda.
enum Folder {
    /// Nada que dê um Livro.
    Empty,
    /// Só imagens: a pasta é um Livro.
    Book,
    /// Há pacotes (CBZ, ZIP, 7z, RAR, PDF): são várias Fontes.
    Shelf(Vec<Source>),
}

/// Como [`walk`], não segue atalhos para pastas.
fn scan(dir: &Path) -> io::Result<Folder> {
    let (mut sources, mut images) = (Vec::new(), Vec::new());
    let (mut archives, mut pages) = (false, false);
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if is_hidden(&file) {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            match scan(&path)? {
                Folder::Empty => {}
                Folder::Book => {
                    pages = true;
                    sources.push(Source::Path(path));
                }
                Folder::Shelf(inner) => {
                    archives = true;
                    sources.extend(inner);
                }
            }
        } else if path.is_file() {
            if is_archive(&path) {
                archives = true;
                sources.push(Source::Path(path));
            } else if matches!(kind(&file), Kind::Image | Kind::UnsupportedImage) {
                pages = true;
                // Ao lado dos arquivos, a arte da série não é um Livro.
                if !is_folder_art(&path) {
                    images.push(path);
                }
            }
        }
    }
    if !archives {
        return Ok(if pages { Folder::Book } else { Folder::Empty });
    }
    let order =
        |a: &Path, b: &Path| natural::compare_paths(&a.to_string_lossy(), &b.to_string_lossy());
    if !images.is_empty() {
        images.sort_by(|a, b| order(a, b));
        sources.push(Source::Images(images));
    }
    sources.sort_by(|a, b| order(a.path(), b.path()));
    Ok(Folder::Shelf(sources))
}

/// Os nomes que outros leitores dão à imagem de capa de uma pasta.
fn is_folder_art(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|stem| {
            ["cover", "folder", "poster"]
                .iter()
                .any(|art| stem.eq_ignore_ascii_case(art))
        })
}

enum Origin {
    Entry(usize),
    File(PathBuf),
}

struct Image {
    /// Caminho dentro da Fonte, separado por `/`.
    name: String,
    origin: Origin,
}

/// Teto para o `ComicInfo.xml`, que tem poucos KB.
const MAX_INFO_BYTES: u64 = 1024 * 1024;

/// As imagens de uma Fonte, em ordem de leitura.
pub struct Pages(Vec<Section>);

/// Um trecho das Páginas: a Fonte inteira ou uma das reunidas em uma Junção.
struct Section {
    /// O nome da Fonte, para dizer qual está sendo aberta.
    name: String,
    /// Só em uma Junção: o Livro que a Fonte era e o nome dele.
    part: Option<(BookId, String)>,
    pages: Listing,
}

impl Pages {
    pub fn open(source: &Source) -> Result<Self, Error> {
        let Source::Joined(parts) = source else {
            let pages = Listing::open(source)?;
            let name = source.title();
            return Ok(Self(vec![Section {
                name,
                part: None,
                pages,
            }]));
        };
        let sections = parts.iter().map(|part| {
            Ok(Section {
                name: part.source.title(),
                part: Some((part.id, part.details.name())),
                pages: Listing::open(&part.source)?,
            })
        });
        Ok(Self(sections.collect::<Result<_, Error>>()?))
    }

    pub fn len(&self) -> usize {
        self.0.iter().map(|section| section.pages.len()).sum()
    }

    /// As Fontes, em ordem de leitura: o nome de cada uma e quantas imagens
    /// tem.
    pub fn sources(&self) -> Vec<(String, usize)> {
        self.0
            .iter()
            .map(|section| (section.name.clone(), section.pages.len()))
            .collect()
    }

    /// Se há um pacote que só entrega as imagens depois de descompactado.
    pub fn needs_unpacking(&self) -> bool {
        self.0.iter().any(|section| {
            matches!(
                section.pages.package,
                Some(Package::SevenZ(_) | Package::Rar(_))
            )
        })
    }

    /// Descompacta de uma vez a Fonte de número `source`, se ela precisa.
    pub fn unpack(&mut self, source: usize) -> Result<(), Error> {
        self.0[source].pages.unpack()
    }

    /// O trecho da posição `page` e a posição dentro dele.
    fn find(&self, mut page: usize) -> (usize, usize) {
        let mut section = 0;
        while page >= self.0[section].pages.len() {
            page -= self.0[section].pages.len();
            section += 1;
        }
        (section, page)
    }

    /// O Capítulo da imagem na posição `page`: o número do trecho, que separa
    /// Fontes de mesmo nome, e o nome no índice. Em uma Junção, cada Fonte é um
    /// Capítulo, e as subpastas dela são Capítulos com o nome dela na frente.
    pub fn chapter(&self, page: usize) -> Option<(usize, String)> {
        let (section, page) = self.find(page);
        let Section { part, pages, .. } = &self.0[section];
        let label = match (part, pages.chapter(page)) {
            (None, folder) => folder?,
            (Some((_, name)), None) => name.clone(),
            (Some((_, name)), Some(folder)) => format!("{name} / {folder}"),
        };
        Some((section, label))
    }

    /// O que identifica a imagem na posição `page` dentro da Fonte e o nome
    /// dela. Em uma Junção, a identificação não muda com a ordem.
    pub fn key(&self, page: usize) -> (String, String) {
        let (section, page) = self.find(page);
        let Section { part, pages, .. } = &self.0[section];
        let (key, name) = pages.key(page);
        match part {
            Some((id, part)) => (part_key(*id, &key), format!("{part}/{name}")),
            None => (key, name.to_string()),
        }
    }

    pub fn comic_info(&mut self) -> Option<Vec<u8>> {
        match self.0.as_mut_slice() {
            [
                Section {
                    part: None, pages, ..
                },
            ] => pages.comic_info(),
            _ => None,
        }
    }

    /// O título e o autor gravados em um EPUB ou PDF. Em uma Junção, nada vale para o todo.
    pub(crate) fn file_details(&self) -> Option<Details> {
        match self.0.as_slice() {
            [
                Section {
                    part: None, pages, ..
                },
            ] => match &pages.package {
                Some(Package::Pdf(pdf)) => {
                    let (title, author) = pdf.info();
                    Some(metadata::from_file(&title, &author))
                }
                _ => pages.epub.as_ref().map(|e| e.details.clone()),
            },
            _ => None,
        }
    }

    /// Nome e bytes da imagem na posição `page` da ordem de leitura. Em uma
    /// Junção, o nome diz de qual Fonte ela é.
    pub fn read(&mut self, page: usize) -> Result<(String, Vec<u8>), Error> {
        let (section, page) = self.find(page);
        let Section { part, pages, .. } = &mut self.0[section];
        let part = part.as_ref();
        let named = |name: String| match part {
            Some((_, part)) => format!("{part}/{name}"),
            None => name,
        };
        match pages.read(page) {
            Ok((name, data)) => Ok((named(name), data)),
            Err(Error::CorruptImages { names }) => Err(Error::CorruptImages {
                names: names.into_iter().map(named).collect(),
            }),
            Err(error) => Err(error),
        }
    }
}

/// A chave de uma imagem da Fonte reunida que era o Livro `id`.
pub fn part_key(id: BookId, key: &str) -> String {
    format!("{id}/{key}")
}

/// O pacote de onde as imagens saem, reconhecido pelo conteúdo: a extensão
/// muitas vezes está errada.
enum Package {
    Zip(ZipArchive<BufReader<File>>),
    SevenZ(Box<SevenZ>),
    Rar(Box<Rar>),
    /// As imagens são as das páginas, na ordem delas.
    Pdf(Box<PdfSource>),
}

/// O que separa as entradas de um pacote em imagens e `ComicInfo.xml`.
#[derive(Default)]
struct Entries {
    images: Vec<Image>,
    infos: Vec<Image>,
}

impl Entries {
    fn add(&mut self, index: usize, raw: &str, encrypted: bool) -> Result<(), Error> {
        let parts: Vec<&str> = raw
            .split(['/', '\\'])
            .filter(|p| !matches!(*p, "" | "." | ".."))
            .collect();
        if parts.iter().any(|p| is_hidden(p)) {
            return Ok(());
        }
        let name = parts.join("/");
        let origin = Origin::Entry(index);
        if is_comic_info(&name) && !encrypted {
            self.infos.push(Image { name, origin });
            return Ok(());
        }
        match kind(&name) {
            Kind::Image if encrypted => return Err(Error::PasswordProtected),
            Kind::Image => self.images.push(Image { name, origin }),
            Kind::UnsupportedImage => return Err(Error::UnsupportedImage { name }),
            Kind::Other => {}
        }
        Ok(())
    }
}

/// As imagens de uma Fonte que não é uma Junção.
struct Listing {
    package: Option<Package>,
    images: Vec<Image>,
    /// Quantas pastas do começo do caminho são comuns a todas as imagens.
    wrapper: usize,
    /// Os `ComicInfo.xml` da Fonte.
    infos: Vec<Image>,
    /// Imagens soltas, que não têm um caminho dentro da Fonte.
    loose: bool,
    /// Só em um EPUB, que tem a própria ordem e o próprio índice.
    epub: Option<Epub>,
}

struct Epub {
    /// O Capítulo de cada imagem.
    chapters: Vec<Option<String>>,
    details: Details,
}

impl Listing {
    fn open(source: &Source) -> Result<Self, Error> {
        match source {
            // `Pages::open` abre cada Fonte reunida em separado.
            Source::Joined(_) => Err(Error::UnsupportedSource),
            Source::Images(paths) => Self::files(paths),
            Source::Path(path) => {
                if !path.exists() {
                    return Err(Error::SourceNotFound);
                }
                if path.is_dir() {
                    let (mut images, mut infos) = (Vec::new(), Vec::new());
                    walk(path, "", &mut images, &mut infos)?;
                    return Self::new(None, images, infos);
                }
                if is_archive(path) {
                    Self::archive(path)
                } else {
                    Self::files(std::slice::from_ref(path))
                }
            }
        }
    }

    fn new(
        package: Option<Package>,
        mut images: Vec<Image>,
        infos: Vec<Image>,
    ) -> Result<Self, Error> {
        if images.is_empty() {
            return Err(Error::NoImages);
        }
        images.sort_by(|a, b| natural::compare_paths(&a.name, &b.name));
        // Uma pasta que embrulha tudo não é um Capítulo.
        let folders = |image: &Image| {
            let mut parts: Vec<String> = image.name.split('/').map(String::from).collect();
            parts.pop();
            parts
        };
        let mut common = folders(&images[0]);
        for image in &images[1..] {
            let same = common
                .iter()
                .zip(folders(image))
                .take_while(|(a, b)| *a == b)
                .count();
            common.truncate(same);
        }
        Ok(Self {
            package,
            wrapper: common.len(),
            images,
            infos,
            loose: false,
            epub: None,
        })
    }

    fn files(paths: &[PathBuf]) -> Result<Self, Error> {
        let mut images = Vec::new();
        for path in paths {
            if !path.exists() {
                return Err(Error::SourceNotFound);
            }
            let name = file_name(path);
            match kind(&name) {
                Kind::Image if path.is_file() => images.push(Image {
                    name,
                    origin: Origin::File(path.clone()),
                }),
                Kind::UnsupportedImage => return Err(Error::UnsupportedImage { name }),
                _ => return Err(Error::UnsupportedSource),
            }
        }
        let mut pages = Self::new(None, images, Vec::new())?;
        pages.loose = true;
        Ok(pages)
    }

    fn archive(path: &Path) -> Result<Self, Error> {
        let mut file = File::open(path).map_err(Error::unreadable)?;
        if file.metadata().map_err(Error::unreadable)?.len() == 0 {
            return Err(Error::NoImages);
        }
        let mut start = Vec::new();
        (&mut file)
            .take(6)
            .read_to_end(&mut start)
            .map_err(Error::unreadable)?;
        file.rewind().map_err(Error::unreadable)?;
        let mut entries = Entries::default();
        // Os números das entradas que o pacote terá de abrir.
        let wanted = |entries: &Entries| -> Vec<usize> {
            let both = entries.images.iter().chain(&entries.infos);
            let index = |image: &Image| match image.origin {
                Origin::Entry(index) => Some(index),
                Origin::File(_) => None,
            };
            both.filter_map(index).collect()
        };
        let package = if start.starts_with(b"%PDF") {
            let mut data = Vec::new();
            file.read_to_end(&mut data).map_err(Error::unreadable)?;
            let package = PdfSource::open(data)?;
            entries.images = (0..package.len())
                .map(|index| Image {
                    name: format!("página {}", index + 1),
                    origin: Origin::Entry(index),
                })
                .collect();
            Package::Pdf(Box::new(package))
        } else if start.starts_with(b"Rar!") {
            let (mut package, files) = Rar::open(path)?;
            for entry in files {
                entries.add(entry.index, &entry.name, entry.encrypted)?;
            }
            package.want(wanted(&entries).into_iter());
            Package::Rar(Box::new(package))
        } else if start == b"7z\xBC\xAF\x27\x1C" {
            let mut package = SevenZ::open(file)?;
            for (index, name, encrypted) in package.files() {
                entries.add(index, name, encrypted)?;
            }
            package.want(wanted(&entries).into_iter());
            Package::SevenZ(Box::new(package))
        } else {
            let mut zip = ZipArchive::new(BufReader::new(file)).map_err(Error::unreadable)?;
            if is_epub_name(path) || ebook::is_epub(&mut zip) {
                return Ok(Self::epub(ebook::open(&mut zip)?, zip));
            }
            for index in 0..zip.len() {
                let entry = zip.by_index_raw(index).map_err(Error::unreadable)?;
                if !entry.is_dir() {
                    let name = entry.name().map_err(Error::unreadable)?;
                    entries.add(index, &name, entry.encrypted())?;
                }
            }
            Package::Zip(zip)
        };
        Self::new(Some(package), entries.images, entries.infos)
    }

    fn epub(book: ebook::Book, zip: ZipArchive<BufReader<File>>) -> Self {
        let (images, chapters) = (book.images.into_iter())
            .map(|image| {
                let origin = Origin::Entry(image.index);
                let name = image.name;
                (Image { name, origin }, image.chapter)
            })
            .unzip();
        Self {
            package: Some(Package::Zip(zip)),
            images,
            wrapper: 0,
            infos: Vec::new(),
            loose: false,
            epub: Some(Epub {
                chapters,
                details: book.details,
            }),
        }
    }

    fn len(&self) -> usize {
        self.images.len()
    }

    fn unpack(&mut self) -> Result<(), Error> {
        let mut entries: Vec<usize> = (self.images.iter())
            .filter_map(|image| match image.origin {
                Origin::Entry(index) => Some(index),
                Origin::File(_) => None,
            })
            .collect();
        // A última primeiro: chegar até ela descompacta as anteriores.
        entries.sort_unstable_by(|a, b| b.cmp(a));
        match &mut self.package {
            Some(Package::SevenZ(package)) => {
                for index in entries {
                    package.extract(index, MAX_IMAGE_BYTES)?;
                }
            }
            Some(Package::Rar(package)) => {
                for index in entries {
                    package.extract(index, MAX_IMAGE_BYTES)?;
                }
            }
            Some(Package::Zip(_) | Package::Pdf(_)) | None => {}
        }
        Ok(())
    }

    /// O Capítulo da imagem na posição `page`: as pastas onde ela está, ou o
    /// marcador do PDF.
    fn chapter(&self, page: usize) -> Option<String> {
        if let (Some(Package::Pdf(pdf)), Origin::Entry(index)) =
            (&self.package, &self.images[page].origin)
        {
            return pdf.chapter(*index);
        }
        // As pastas de dentro de um EPUB não são Capítulos.
        if let Some(epub) = &self.epub {
            return epub.chapters[page].clone();
        }
        let parts: Vec<&str> = self.images[page].name.split('/').collect();
        let folders = &parts[self.wrapper..parts.len() - 1];
        (!folders.is_empty()).then(|| folders.join(" / "))
    }

    /// O que identifica a imagem na posição `page` dentro da Fonte e o nome
    /// dela. Imagens soltas podem repetir o nome, então valem pelo caminho.
    fn key(&self, page: usize) -> (String, &str) {
        let image = &self.images[page];
        let key = match (&self.package, &image.origin) {
            (None, Origin::File(path)) if self.loose => path.to_string_lossy().into_owned(),
            _ => image.name.clone(),
        };
        (key, &image.name)
    }

    /// O `ComicInfo.xml` do Livro: o que está na raiz ou em uma pasta que
    /// embrulha todas as imagens. O de um Capítulo não vale para o Livro.
    fn comic_info(&mut self) -> Option<Vec<u8>> {
        let folder = |name: &str| name.rfind('/').map_or(0, |slash| slash + 1);
        let info = self
            .infos
            .iter()
            .filter(|info| {
                let prefix = &info.name[..folder(&info.name)];
                self.images.iter().all(|i| i.name.starts_with(prefix))
            })
            .min_by_key(|info| folder(&info.name))?;
        let mut data = Vec::new();
        match &info.origin {
            Origin::File(path) => File::open(path)
                .ok()?
                .take(MAX_INFO_BYTES)
                .read_to_end(&mut data)
                .ok()?,
            Origin::Entry(index) => match self.package.as_mut()? {
                Package::Zip(zip) => zip
                    .by_index(*index)
                    .ok()?
                    .take(MAX_INFO_BYTES)
                    .read_to_end(&mut data)
                    .ok()?,
                Package::SevenZ(package) => {
                    File::open(package.extract(*index, MAX_INFO_BYTES).ok()??)
                        .ok()?
                        .read_to_end(&mut data)
                        .ok()?
                }
                Package::Rar(package) => File::open(package.extract(*index, MAX_INFO_BYTES).ok()??)
                    .ok()?
                    .read_to_end(&mut data)
                    .ok()?,
                Package::Pdf(_) => return None,
            },
        };
        Some(data)
    }

    /// Nome e bytes da imagem na posição `page` da ordem de leitura.
    fn read(&mut self, page: usize) -> Result<(String, Vec<u8>), Error> {
        let Image { name, origin } = &self.images[page];
        let name = name.clone();
        let corrupt = || Error::corrupt(&name);
        let data = match origin {
            // Um arquivo que não abre é uma imagem com defeito, não a Fonte toda.
            Origin::File(path) => File::open(path)
                .and_then(read_limited)
                .map_err(|_| corrupt())?,
            Origin::Entry(index) => match self.package.as_mut().ok_or_else(corrupt)? {
                Package::Zip(zip) => {
                    let entry = zip.by_index(*index).map_err(|error| match error {
                        ZipError::Io(error) => Error::unreadable(error),
                        _ => corrupt(),
                    })?;
                    read_limited(entry).map_err(|_| corrupt())?
                }
                Package::SevenZ(package) => {
                    let path = package.extract(*index, MAX_IMAGE_BYTES)?;
                    File::open(path.ok_or_else(corrupt)?)
                        .and_then(read_limited)
                        .map_err(|_| corrupt())?
                }
                Package::Rar(package) => {
                    let path = package.extract(*index, MAX_IMAGE_BYTES)?;
                    File::open(path.ok_or_else(corrupt)?)
                        .and_then(read_limited)
                        .map_err(|_| corrupt())?
                }
                Package::Pdf(pdf) => pdf.read(*index).ok_or_else(corrupt)?,
            },
        };
        if data.len() as u64 > MAX_IMAGE_BYTES {
            return Err(corrupt());
        }
        Ok((name, data))
    }
}

fn read_limited(input: impl Read) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    input.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut data)?;
    Ok(data)
}

/// Junta as imagens de uma pasta e das subpastas. Atalhos para pastas não são
/// seguidos, para não dar voltas.
fn walk(
    dir: &Path,
    prefix: &str,
    images: &mut Vec<Image>,
    infos: &mut Vec<Image>,
) -> Result<(), Error> {
    for entry in fs::read_dir(dir).map_err(Error::unreadable)? {
        let entry = entry.map_err(Error::unreadable)?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if is_hidden(&file) {
            continue;
        }
        let path = entry.path();
        let name = format!("{prefix}{file}");
        if entry.file_type().map_err(Error::unreadable)?.is_dir() {
            walk(&path, &format!("{name}/"), images, infos)?;
        } else if path.is_file() && is_comic_info(&file) {
            infos.push(Image {
                name,
                origin: Origin::File(path),
            });
        } else if path.is_file() {
            match kind(&file) {
                Kind::Image => images.push(Image {
                    name,
                    origin: Origin::File(path),
                }),
                Kind::UnsupportedImage => return Err(Error::UnsupportedImage { name }),
                Kind::Other => {}
            }
        }
    }
    Ok(())
}

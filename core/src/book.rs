//! De uma Fonte a um Livro gravado.

use std::{
    collections::{BTreeSet, HashSet},
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::BufWriter,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

use crate::{
    Choice, Details, DoublePages, Error, Folders, Format, ReadingDirection,
    adjust::{Adjustments, Histogram, Levels},
    converter::Converter,
    destination::{self, Destination},
    epub::EpubWriter,
    page,
    profile::{self, Profile},
    source::{Pages, Source},
    split::{self, Block, PAGE_OVERHEAD},
};

/// Apaga o que uma conversão interrompida deixou pelo caminho: a área de
/// trabalho e as cópias pela metade nas pastas de destino.
pub fn remove_leftovers(work: &Path, destinations: &[&Path]) {
    for entry in fs::read_dir(work).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("job-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    for dir in destinations {
        destination::remove_temporaries(dir);
    }
}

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

/// Se a maioria das imagens é mais larga que alta. Num livro assim, imagem em
/// paisagem é uma Página, e não duas lado a lado.
pub fn is_landscape_book(pages: &mut Pages) -> bool {
    let total = pages.len();
    let (mut landscape, mut others) = (0, 0);
    // Para assim que a maioria estiver decidida.
    for index in 0..total {
        if pages
            .read(index)
            .is_ok_and(|(_, data)| page::is_landscape(&data))
        {
            landscape += 1;
        } else {
            others += 1;
        }
        if landscape * 2 > total {
            return true;
        }
        if others * 2 >= total {
            break;
        }
    }
    false
}

/// O que está sendo feito com um Livro em conversão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "name", rename_all = "camelCase")]
pub enum Stage {
    /// Tirando as imagens de uma Fonte; em uma Junção, uma de cada vez.
    Unpacking { source: String },
    /// Transformando as imagens em Páginas.
    Converting,
    /// Gravando o arquivo do Livro.
    Writing { format: Format },
}

/// A porcentagem de um Livro, contada em unidades de trabalho. Avisa quando a
/// etapa ou a porcentagem mudam.
struct Meter<'a> {
    total: usize,
    done: usize,
    stage: Stage,
    last: Option<(Stage, u8)>,
    report: &'a mut dyn FnMut(Stage, u8),
}

impl Meter<'_> {
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.at(self.done);
    }

    fn advance(&mut self, units: usize) {
        self.at(self.done + units);
    }

    fn at(&mut self, done: usize) {
        self.done = done;
        // Os 100% são só de quem já está gravado.
        let percent = (done * 100 / self.total).min(99) as u8;
        self.send(percent);
    }

    fn finish(&mut self) {
        self.send(100);
    }

    fn send(&mut self, percent: u8) {
        let now = (self.stage.clone(), percent);
        if self.last.as_ref() != Some(&now) {
            (self.report)(now.0.clone(), percent);
            self.last = Some(now);
        }
    }
}

/// Um Livro gravado.
pub struct Made {
    /// Um arquivo, ou um por Parte, em ordem.
    pub files: Vec<PathBuf>,
    /// Imagens que ficaram de fora, em ordem de leitura.
    pub missing: Vec<String>,
}

/// As escolhas para um Livro.
pub struct Options {
    pub profile: &'static Profile,
    pub adjustments: Adjustments,
    pub format: Format,
    pub direction: ReadingDirection,
    pub double_pages: DoublePages,
    /// O Livro sai sem as imagens que não puderam ser lidas; sem isto,
    /// qualquer uma delas impede o Livro.
    pub skip_corrupt: bool,
}

/// Um Livro da Fila, como será gravado.
pub struct Book<'a> {
    pub source: &'a Source,
    pub details: &'a Details,
    /// A chave da imagem escolhida para a Capa; `None` é a primeira.
    pub cover: Option<&'a str>,
    /// As chaves das imagens marcadas com "Não dividir".
    pub whole: &'a BTreeSet<String>,
    /// A imagem de fora da Fonte que vale como Capa. Se não abrir, vale a da
    /// Fonte.
    pub external_cover: Option<&'a Path>,
}

/// Quantas imagens da Fonte a estimativa converte, no máximo.
const SAMPLES: usize = 16;

/// O tamanho previsto de um EPUB, antes da conversão. É aproximado.
pub struct Size {
    pub bytes: u64,
    /// Uma entrada por imagem da Fonte, todas com o tamanho médio.
    pub blocks: Vec<Block>,
}

/// O tamanho aproximado do EPUB, sem gravar nada: converte na memória algumas
/// imagens espalhadas pela Fonte e estende a média às outras. Uma imagem que
/// não abre fica fora da conta.
pub fn estimate_epub(source: &Source, options: &Options) -> Result<Size, Error> {
    let &Options {
        profile,
        adjustments,
        direction,
        double_pages,
        ..
    } = options;
    let mut pages = Pages::open(source)?;
    let count = pages.len();
    let samples = count.min(SAMPLES);
    // O meio de cada trecho, para a capa e os créditos não pesarem demais.
    let picked: Vec<usize> = (0..samples)
        .map(|i| (2 * i + 1) * count / (2 * samples))
        .collect();
    let mut tones = Histogram::default();
    if adjustments.contrast && profile.screen.is_some() {
        for &index in &picked {
            if let Ok((_, data)) = pages.read(index) {
                page::measure(&data, profile, &adjustments, &mut tones);
            }
        }
    }
    let levels = tones.levels();
    let (mut bytes, mut read) = (0u64, 0u64);
    let mut names = Vec::new();
    for index in picked {
        let views = pages.read(index).and_then(|(name, data)| {
            page::render(
                &name,
                data,
                profile,
                &adjustments,
                levels.as_ref(),
                direction,
                page::Shows::Pages(double_pages),
            )
        });
        match views {
            Ok(views) => {
                read += 1;
                bytes += views
                    .iter()
                    .map(|view| view.jpeg.len() as u64 + PAGE_OVERHEAD)
                    .sum::<u64>();
            }
            Err(Error::CorruptImages { names: corrupt }) => names.extend(corrupt),
            Err(error) => return Err(error),
        }
    }
    if read == 0 {
        return Err(Error::NoReadableImages { names });
    }
    let average = bytes / read;
    let mut chapters = HashSet::new();
    let blocks = (0..count)
        .map(|index| Block {
            bytes: average,
            opens_chapter: pages
                .chapter(index)
                .is_some_and(|chapter| chapters.insert(chapter.clone())),
        })
        .collect();
    Ok(Size {
        bytes: bytes * count as u64 / read,
        blocks,
    })
}

/// Como as imagens de um Livro viram Páginas. A conversão e o preview passam
/// por aqui, para mostrarem a mesma coisa.
pub struct Treatment {
    profile: &'static Profile,
    adjustments: Adjustments,
    levels: Option<Levels>,
    direction: ReadingDirection,
    double_pages: DoublePages,
    /// A maioria das imagens é mais larga que alta.
    landscape: bool,
}

impl Treatment {
    /// Se o Livro inteiro é medido antes da primeira Página: o contraste vale
    /// para ele todo, para sair igual em todas.
    pub fn measures(options: &Options) -> bool {
        options.adjustments.contrast && options.profile.screen.is_some()
    }

    /// Com os tons já medidos, se [`Self::measures`] pediu.
    pub fn new(pages: &mut Pages, options: &Options, tones: &Histogram) -> Self {
        Self::with(options, tones, is_landscape_book(pages))
    }

    /// Como [`Self::new`], para quem já sabe se o Livro é em paisagem.
    pub fn with(options: &Options, tones: &Histogram, landscape: bool) -> Self {
        Self {
            profile: options.profile,
            adjustments: options.adjustments,
            levels: tones.levels(),
            direction: options.direction,
            // Nele, a imagem em paisagem é girada, para encher a tela.
            double_pages: if landscape {
                DoublePages::Rotate
            } else {
                options.double_pages
            },
            landscape,
        }
    }

    /// As Páginas de uma imagem da Fonte, na ordem de leitura. Com
    /// `keep_whole`, a Página dupla sai inteira e girada.
    pub fn pages(
        &self,
        name: &str,
        data: Vec<u8>,
        keep_whole: bool,
    ) -> Result<Vec<page::Page>, Error> {
        let double_pages = if keep_whole {
            DoublePages::Rotate
        } else {
            self.double_pages
        };
        self.render(name, data, page::Shows::Pages(double_pages))
    }

    /// Se a imagem é tratada como Página dupla e há o que mudar com "Não
    /// dividir": o Perfil "Original" não altera as imagens, e girando todas as
    /// Páginas duplas ela já sai inteira.
    pub fn may_keep_whole(&self, data: &[u8]) -> bool {
        self.profile.screen.is_some()
            && self.double_pages != DoublePages::Rotate
            && page::is_landscape(data)
    }

    fn render(
        &self,
        name: &str,
        data: Vec<u8>,
        shows: page::Shows,
    ) -> Result<Vec<page::Page>, Error> {
        page::render(
            name,
            data,
            self.profile,
            &self.adjustments,
            self.levels.as_ref(),
            self.direction,
            shows,
        )
    }
}

/// Uma Página já tratada, guardada na área de trabalho até o Livro ser gravado.
struct Spooled {
    path: PathBuf,
    width: u32,
    height: u32,
}

/// O que uma imagem da Fonte põe no Livro.
struct Image {
    pages: Vec<Spooled>,
    /// O Capítulo que começa aqui.
    chapter: Option<String>,
}

/// `None` se o usuário pulou o Livro porque o arquivo já existia. Um EPUB que
/// passaria de `limit` bytes sai em Partes.
#[allow(clippy::too_many_arguments)]
pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    destination: &Destination,
    book: &Book,
    options: &Options,
    limit: u64,
    on_progress: &mut dyn FnMut(Stage, u8),
    ask: &mut dyn FnMut(&Path) -> Choice,
) -> Result<Option<Made>, Error> {
    let &Options {
        profile,
        adjustments,
        format,
        direction,
        skip_corrupt,
        ..
    } = options;
    let mut pages = Pages::open(book.source)?;
    let title = book.details.name();

    // Pergunta antes de converter, para "pular" não custar a conversão.
    destination.prepare()?;
    let name = destination::file_name(&title);
    let existing = destination.existing(&name, format);
    let choice = existing.first().map(|file| ask(file));
    if choice == Some(Choice::Skip) {
        return Ok(None);
    }

    let work = WorkDir::new(&folders.work)?;
    // No "Original" as imagens ficam como são, e o Livro declara a tela padrão.
    let screen = profile
        .screen
        .or(profile::default().screen)
        .expect("o Perfil padrão tem tela");
    // O contraste é medido no Livro inteiro antes da primeira Página, para
    // sair igual em todas.
    let measure = Treatment::measures(options);
    // O peso de cada etapa, por imagem da Fonte. No "Original" as Páginas saem
    // quase de graça e a gravação é que demora.
    let unpack = usize::from(measure || pages.needs_unpacking());
    let convert = if profile.screen.is_some() { 3 } else { 1 };
    let write = match format {
        // Juntar as Páginas no arquivo, ou nos das Partes.
        Format::Epub => 1,
        _ if profile.screen.is_some() => 3,
        _ => 6,
    };
    let mut meter = Meter {
        // Uma unidade a mais para pôr o Livro na pasta.
        total: pages.len() * (unpack + convert + write) + 1,
        done: 0,
        stage: Stage::Converting,
        last: None,
        report: on_progress,
    };
    let mut tones = Histogram::default();
    let mut first = 0;
    for (source, (name, images)) in pages.sources().into_iter().enumerate() {
        meter.enter(Stage::Unpacking { source: name });
        pages.unpack(source)?;
        if measure {
            for index in first..first + images {
                // O que não puder ser lido é recusado na hora de virar Página.
                if let Ok((_, data)) = pages.read(index) {
                    page::measure(&data, profile, &adjustments, &mut tones);
                }
                meter.advance(1);
            }
        } else {
            meter.advance(images * unpack);
        }
        first += images;
    }
    meter.enter(Stage::Converting);
    let treatment = Treatment::new(&mut pages, options, &tones);
    let mut hash = DefaultHasher::new();
    title.hash(&mut hash);
    book.details.series.hash(&mut hash);
    direction.code().hash(&mut hash);
    // A da primeira imagem que abrir vale se a escolhida não existir ou não
    // abrir.
    let (mut first_cover, mut chosen_cover) = (None, None);
    // Segue até o fim para o usuário saber de todas as imagens de uma vez.
    let mut missing = Vec::new();
    let mut chapters = HashSet::new();
    let (mut images, mut blocks) = (Vec::new(), Vec::new());
    let mut spooled = 0;
    for page in 0..pages.len() {
        let key = pages.key(page).0;
        let chosen = book.cover == Some(key.as_str());
        let keep_whole = book.whole.contains(&key);
        let mut cover = None;
        match pages.read(page).and_then(|(name, data)| {
            if chosen || first_cover.is_none() {
                cover = treatment
                    .render(
                        &name,
                        data.clone(),
                        page::Shows::Cover {
                            whole: treatment.landscape,
                        },
                    )
                    .ok()
                    .and_then(|views| views.into_iter().next());
            }
            treatment.pages(&name, data, keep_whole)
        }) {
            Ok(views) => {
                if chosen {
                    chosen_cover = cover;
                } else if first_cover.is_none() {
                    first_cover = cover;
                }
                // Só aqui, para o Capítulo apontar para uma Página que existe.
                let chapter = pages
                    .chapter(page)
                    .filter(|chapter| chapters.insert((*chapter).clone()))
                    .map(|chapter| chapter.1.clone());
                chapter.hash(&mut hash);
                let (mut bytes, mut kept) = (0, Vec::new());
                for page::Page {
                    jpeg,
                    width,
                    height,
                } in views
                {
                    jpeg.hash(&mut hash);
                    bytes += jpeg.len() as u64 + PAGE_OVERHEAD;
                    let path = work.0.join(format!("{spooled}.jpg"));
                    spooled += 1;
                    fs::write(&path, jpeg).map_err(Error::write)?;
                    kept.push(Spooled {
                        path,
                        width,
                        height,
                    });
                }
                blocks.push(Block {
                    bytes,
                    opens_chapter: chapter.is_some(),
                });
                images.push(Image {
                    pages: kept,
                    chapter,
                });
            }
            Err(Error::CorruptImages { names }) => missing.extend(names),
            Err(error) => return Err(error),
        }
        meter.advance(convert);
    }
    if missing.len() == pages.len() {
        return Err(Error::NoReadableImages { names: missing });
    }
    if !skip_corrupt && !missing.is_empty() {
        return Err(Error::CorruptImages { names: missing });
    }
    meter.enter(Stage::Writing { format });
    let external_cover = book
        .external_cover
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|data| treatment.render("Capa", data, page::Shows::External).ok())
        .and_then(|views| views.into_iter().next());
    let mut cover = external_cover
        .or(chosen_cover)
        .or(first_cover)
        .map(|cover| cover.jpeg);
    cover.hash(&mut hash);
    let id = format!("urn:tanko:{:016x}", hash.finish());

    // Só o EPUB é dividido: os outros Formatos vão por cabo, sem limite.
    let starts = if format == Format::Epub {
        // Sem Capa renderizada, a primeira Página faz o papel dela.
        let cover_size = cover.as_ref().map_or_else(
            || blocks.first().map_or(0, |block| block.bytes),
            |jpeg| jpeg.len() as u64,
        );
        split::plan(&blocks, split::budget(limit, cover_size))
    } else {
        vec![0]
    };
    let count = starts.len();
    // Todas as Partes têm a mesma Capa, mesmo quando é a primeira Página.
    if count > 1
        && cover.is_none()
        && let Some(first) = images.first().and_then(|image| image.pages.first())
    {
        cover = Some(fs::read(&first.path).map_err(Error::write)?);
    }
    let mut built = Vec::new();
    let mut images = images.into_iter();
    // O Capítulo em que a leitura está, para a Parte que começa no meio dele.
    let mut reading = None;
    for (index, &start) in starts.iter().enumerate() {
        let number = index + 1;
        let end = starts.get(number).copied().unwrap_or(blocks.len());
        let path = work.0.join(format!("livro-{number}.epub"));
        let out = BufWriter::new(File::create(&path).map_err(Error::write)?);
        let mut epub = EpubWriter::new(out, screen, direction)?;
        for (position, image) in images.by_ref().take(end - start).enumerate() {
            match image.chapter {
                Some(label) => {
                    epub.chapter(&label);
                    reading = Some(label);
                }
                None if position == 0 => {
                    if let Some(label) = &reading {
                        epub.chapter(label);
                    }
                }
                None => {}
            }
            for page in image.pages {
                let jpeg = fs::read(&page.path).map_err(Error::write)?;
                epub.page(&jpeg, page.width, page.height)?;
                // Já está no EPUB; não precisa ocupar o disco duas vezes.
                let _ = fs::remove_file(&page.path);
            }
            // Nos outros Formatos este EPUB é só o começo da gravação.
            if format == Format::Epub {
                meter.advance(write);
            }
        }
        if let Some(cover) = &cover {
            epub.cover(cover.clone());
        }
        if !book.details.series.is_empty() {
            epub.series(&book.details.series, book.details.volume);
        }
        epub.author(&book.details.author);
        if count == 1 {
            epub.finish(&title, &id)?;
        } else {
            let title = format!("{title} ({number}/{count})");
            epub.finish(&title, &format!("{id}-{number}"))?;
        }
        built.push(path);
    }

    // O EPUB é o próprio Livro; os outros Formatos saem dele.
    if format != Format::Epub {
        let converted = work.0.join(format!("livro.{}", format.extension()));
        let (start, budget) = (meter.done, pages.len() * write);
        converter.convert(
            &built[0],
            &converted,
            format == Format::Azw3,
            &mut |done, total| meter.at(start + budget * done / total.max(1)),
        )?;
        built = vec![converted];
    }
    let files = destination.publish(&built, &name, format, choice, ask)?;
    if files.is_some() {
        meter.finish();
    }
    Ok(files.map(|files| Made { files, missing }))
}

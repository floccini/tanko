//! De uma Fonte a um Livro gravado.

use std::{
    collections::HashSet,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io::BufWriter,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    Choice, Details, DoublePages, Error, Folders, Format, ReadingDirection,
    adjust::{Adjustments, Histogram, Levels},
    converter::Converter,
    destination::{self, Destination},
    epub::EpubWriter,
    page,
    profile::{self, Profile},
    source::{Pages, Source},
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

/// Um Livro gravado.
pub struct Made {
    pub path: PathBuf,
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
    /// A imagem de fora da Fonte que vale como Capa. Se não abrir, vale a da
    /// Fonte.
    pub external_cover: Option<&'a Path>,
}

/// Quantas imagens da Fonte a estimativa converte, no máximo.
const SAMPLES: usize = 16;
/// O que cada Página leva no EPUB além da imagem: o XHTML e os cabeçalhos.
const PAGE_OVERHEAD: u64 = 1024;

/// O tamanho aproximado do EPUB, sem gravar nada: converte na memória algumas
/// imagens espalhadas pela Fonte e estende a média às outras. Uma imagem que
/// não abre fica fora da conta.
pub fn estimate_epub(source: &Source, options: &Options) -> Result<u64, Error> {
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
    Ok(bytes * count as u64 / read)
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
    /// Quantas imagens são medidas antes da primeira Página: o contraste vale
    /// para o Livro inteiro, para sair igual em todas.
    pub fn measures(pages: &Pages, options: &Options) -> usize {
        if options.adjustments.contrast && options.profile.screen.is_some() {
            pages.len()
        } else {
            0
        }
    }

    /// Mede o Livro inteiro. `on_measured` recebe quantas imagens já foram e
    /// devolve `false` para desistir.
    pub fn of(
        pages: &mut Pages,
        options: &Options,
        on_measured: &mut dyn FnMut(usize) -> bool,
    ) -> Option<Self> {
        let &Options {
            profile,
            adjustments,
            direction,
            double_pages,
            ..
        } = options;
        let mut tones = Histogram::default();
        for index in 0..Self::measures(pages, options) {
            // O que não puder ser lido é recusado na hora de virar Página.
            if let Ok((_, data)) = pages.read(index) {
                page::measure(&data, profile, &adjustments, &mut tones);
            }
            if !on_measured(index + 1) {
                return None;
            }
        }
        let landscape = is_landscape_book(pages);
        Some(Self {
            profile,
            adjustments,
            levels: tones.levels(),
            direction,
            // Nele, a imagem em paisagem é girada, para encher a tela.
            double_pages: if landscape {
                DoublePages::Rotate
            } else {
                double_pages
            },
            landscape,
        })
    }

    /// As Páginas de uma imagem da Fonte, na ordem de leitura.
    pub fn pages(&self, name: &str, data: Vec<u8>) -> Result<Vec<page::Page>, Error> {
        self.render(name, data, page::Shows::Pages(self.double_pages))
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

/// `None` se o usuário pulou o Livro porque o arquivo já existia.
pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    destination: &Destination,
    book: &Book,
    options: &Options,
    on_progress: &mut dyn FnMut(usize, usize),
    ask: &mut dyn FnMut(&Path) -> Choice,
) -> Result<Option<Made>, Error> {
    let &Options {
        profile,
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
    let target = destination
        .dir
        .join(format!("{name}.{}", format.extension()));
    let choice = target.exists().then(|| ask(&target));
    if choice == Some(Choice::Skip) {
        return Ok(None);
    }

    let work = WorkDir::new(&folders.work)?;
    let epub_path = work.0.join("livro.epub");
    // No "Original" as imagens ficam como são, e o Livro declara a tela padrão.
    let screen = profile
        .screen
        .or(profile::default().screen)
        .expect("o Perfil padrão tem tela");
    let out = BufWriter::new(File::create(&epub_path).map_err(Error::write)?);
    let mut epub = EpubWriter::new(out, screen, direction)?;
    let measuring = Treatment::measures(&pages, options);
    // Um passo por imagem medida, um por imagem da Fonte convertida e um para
    // gravar o Livro.
    let total = measuring + pages.len() + 1;
    let treatment = Treatment::of(&mut pages, options, &mut |done| {
        on_progress(done, total);
        true
    })
    .expect("a conversão não desiste de medir");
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
    for page in 0..pages.len() {
        let chosen = book.cover == Some(pages.key(page).0.as_str());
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
            treatment.pages(&name, data)
        }) {
            Ok(views) => {
                if chosen {
                    chosen_cover = cover;
                } else if first_cover.is_none() {
                    first_cover = cover;
                }
                // Só aqui, para o Capítulo apontar para uma Página que existe.
                if let Some(chapter) = pages.chapter(page)
                    && chapters.insert(chapter.clone())
                {
                    chapter.1.hash(&mut hash);
                    epub.chapter(&chapter.1);
                }
                for page::Page {
                    jpeg,
                    width,
                    height,
                } in views
                {
                    jpeg.hash(&mut hash);
                    epub.page(&jpeg, width, height)?;
                }
            }
            Err(Error::CorruptImages { names }) => missing.extend(names),
            Err(error) => return Err(error),
        }
        on_progress(measuring + page + 1, total);
    }
    if missing.len() == pages.len() {
        return Err(Error::NoReadableImages { names: missing });
    }
    if !skip_corrupt && !missing.is_empty() {
        return Err(Error::CorruptImages { names: missing });
    }
    let external_cover = book
        .external_cover
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|data| treatment.render("Capa", data, page::Shows::External).ok())
        .and_then(|views| views.into_iter().next());
    if let Some(cover) = external_cover.or(chosen_cover).or(first_cover) {
        cover.jpeg.hash(&mut hash);
        epub.cover(cover.jpeg);
    }
    if !book.details.series.is_empty() {
        epub.series(&book.details.series, book.details.volume);
    }
    epub.author(&book.details.author);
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
    Ok(path.map(|path| Made { path, missing }))
}

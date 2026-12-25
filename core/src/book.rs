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
    DoublePages, Error, Folders, Format, ReadingDirection,
    converter::Converter,
    epub::EpubWriter,
    page,
    profile::{self, Profile},
    source::{Pages, Source},
};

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

/// As escolhas que valem para o Livro inteiro.
pub struct Options {
    pub profile: &'static Profile,
    pub format: Format,
    pub direction: ReadingDirection,
    pub double_pages: DoublePages,
}

pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    source: &Source,
    options: &Options,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<PathBuf, Error> {
    let &Options {
        profile,
        format,
        direction,
        double_pages,
    } = options;
    let mut pages = Pages::open(source)?;
    let title = source.title();

    let work = WorkDir::new(&folders.work)?;
    let epub_path = work.0.join("livro.epub");
    // No "Original" as imagens ficam como são, e o Livro declara a tela padrão.
    let screen = profile
        .screen
        .or(profile::default().screen)
        .expect("o Perfil padrão tem tela");
    let out = BufWriter::new(File::create(&epub_path).map_err(Error::write)?);
    let mut epub = EpubWriter::new(out, screen, direction)?;
    // Um passo por imagem da Fonte e um para gravar o Livro.
    let total = pages.len() + 1;
    let mut hash = DefaultHasher::new();
    title.hash(&mut hash);
    direction.code().hash(&mut hash);
    let mut chapters = HashSet::new();
    for page in 0..pages.len() {
        if let Some(chapter) = pages.chapter(page)
            && chapters.insert(chapter.clone())
        {
            chapter.hash(&mut hash);
            epub.chapter(&chapter);
        }
        let (name, data) = pages.read(page)?;
        for page::Page {
            jpeg,
            width,
            height,
        } in page::render(&name, data, profile, direction, double_pages)?
        {
            jpeg.hash(&mut hash);
            epub.page(&jpeg, width, height)?;
        }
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
    let path = publish(&built, &folders.books, &title, format.extension())?;
    on_progress(total, total);
    Ok(path)
}

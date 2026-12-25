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
    Error, Folders, Format,
    adjust::{Adjustments, Histogram},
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

pub fn make(
    folders: &Folders,
    converter: &dyn Converter,
    source: &Source,
    profile: &Profile,
    adjustments: &Adjustments,
    format: Format,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<PathBuf, Error> {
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
    let mut epub = EpubWriter::new(out, screen)?;
    // O contraste é medido no Livro inteiro antes da primeira Página, para
    // sair igual em todas.
    let measuring = if adjustments.contrast && profile.screen.is_some() {
        pages.len()
    } else {
        0
    };
    // Um passo por imagem medida, um por Página e um para gravar o Livro.
    let total = measuring + pages.len() + 1;
    let mut tones = Histogram::default();
    for index in 0..measuring {
        // O que não puder ser lido é recusado na hora de virar Página.
        if let Ok((_, data)) = pages.read(index) {
            page::measure(&data, profile, adjustments, &mut tones);
        }
        on_progress(index + 1, total);
    }
    let levels = tones.levels();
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
        let page::Page {
            jpeg,
            width,
            height,
        } = page::render(&name, data, profile, adjustments, levels.as_ref())?;
        jpeg.hash(&mut hash);
        epub.page(&jpeg, width, height)?;
        on_progress(measuring + page + 1, total);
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

//! O Kindle ligado por cabo: o que o envio faz com qualquer um e, em especial,
//! o que aparece como unidade USB. Os que usam MTP ficam em `mtp.rs`.
//!
//! Na unidade USB, a cópia vai para um temporário no próprio Kindle e só no fim ganha o nome
//! do Livro, para uma interrupção não deixar um Livro pela metade.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use sysinfo::{DiskRefreshKind, Disks};

use crate::{Choice, Error, destination};

/// Uma unidade montada no computador.
#[derive(Debug, Clone)]
pub struct Volume {
    pub root: PathBuf,
    /// Bytes livres.
    pub free: u64,
}

/// De onde vêm as unidades ligadas ao computador. Os testes usam uma pasta.
pub trait Usb: Send + Sync {
    fn volumes(&self) -> Vec<Volume>;
}

/// As unidades que o sistema montou.
pub struct Mounted;

impl Usb for Mounted {
    fn volumes(&self) -> Vec<Volume> {
        let kind = DiskRefreshKind::nothing().with_storage();
        let Ok(disks) = Disks::new_with_refreshed_list_specifics(kind) else {
            return Vec::new();
        };
        disks
            .iter()
            .map(|disk| Volume {
                root: disk.mount_point().to_path_buf(),
                free: disk.available_space(),
            })
            .collect()
    }
}

/// Um pedaço por vez, para dar para mostrar quanto já foi.
pub(crate) const CHUNK: usize = 1024 * 1024;

/// O que o envio precisa de um Kindle, ligado de um jeito ou de outro.
pub(crate) trait Kindle {
    /// Olha o aparelho de novo (o espaço livre mudou, ou o cabo saiu) e diz se
    /// ele continua ligado.
    fn refresh(&mut self) -> bool;

    /// Apaga o que uma cópia interrompida deixou no Kindle.
    fn remove_leftovers(&mut self);

    /// Onde está o arquivo com este nome na pasta dos Livros, se há um.
    fn existing(&self, file_name: &str) -> Option<PathBuf>;

    /// Se o arquivo que já está no Kindle é o próprio `book`: a pasta de
    /// destino pode ser o Kindle.
    fn holds(&self, _book: &Path, _file_name: &str) -> bool {
        false
    }

    /// Grava o Livro com este nome, no lugar do que houver.
    fn copy(
        &mut self,
        source: File,
        file_name: &str,
        total: u64,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, Error>;

    /// Grava a miniatura que o Kindle mostra na biblioteca.
    fn install_thumbnail(&mut self, name: &str, image: &[u8]) -> Result<(), Error>;
}

/// Copia o Livro para o Kindle. Se o nome já existe, `choice` é a escolha já
/// feita; sem ela, `ask` pergunta. `None` é "pular".
pub(crate) fn send(
    kindle: &mut dyn Kindle,
    book: &Path,
    choice: Option<Choice>,
    ask: &mut dyn FnMut(&Path) -> Choice,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<Option<PathBuf>, Error> {
    let source = File::open(book).map_err(|_| Error::BookNotFound)?;
    let total = source.metadata().map_err(|_| Error::BookNotFound)?.len();
    let (Some(name), Some(extension)) = (book.file_stem(), book.extension()) else {
        return Err(Error::BookNotFound);
    };
    let (name, extension) = (name.to_string_lossy(), extension.to_string_lossy());
    let mut file_name = format!("{name}.{extension}");
    if let Some(existing) = kindle.existing(&file_name) {
        if kindle.holds(book, &file_name) {
            return Ok(Some(existing));
        }
        match choice.unwrap_or_else(|| ask(&existing)) {
            Choice::Skip => return Ok(None),
            Choice::KeepBoth => {
                file_name = (2..)
                    .map(|n| format!("{name} ({n}).{extension}"))
                    .find(|name| kindle.existing(name).is_none())
                    .expect("há sempre um número livre");
            }
            Choice::Replace => {}
        }
    }
    kindle.copy(source, &file_name, total, progress).map(Some)
}

/// O Kindle que aparece como unidade USB.
pub(crate) struct Drive<'a> {
    usb: &'a dyn Usb,
    documents: PathBuf,
    thumbnails: PathBuf,
    free: u64,
}

impl<'a> Drive<'a> {
    /// O primeiro Kindle ligado: a unidade que tem `documents` e `system`.
    pub fn find(usb: &'a dyn Usb) -> Option<Self> {
        usb.volumes().into_iter().find_map(|Volume { root, free }| {
            let documents = root.join("documents");
            let system = root.join("system");
            (documents.is_dir() && system.is_dir()).then(|| Self {
                usb,
                documents,
                thumbnails: system.join("thumbnails"),
                free,
            })
        })
    }

    fn failure(&self, error: io::Error) -> Error {
        if !self.documents.is_dir() {
            return Error::DeviceDisconnected;
        }
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Error::DeviceFull,
            _ => Error::destination(error, &self.documents),
        }
    }
}

impl Kindle for Drive<'_> {
    fn refresh(&mut self) -> bool {
        let Some(found) = Self::find(self.usb) else {
            return false;
        };
        *self = found;
        true
    }

    fn remove_leftovers(&mut self) {
        destination::remove_temporaries(&self.documents);
        destination::remove_temporaries(&self.thumbnails);
    }

    fn existing(&self, file_name: &str) -> Option<PathBuf> {
        let path = self.documents.join(file_name);
        path.exists().then_some(path)
    }

    fn holds(&self, book: &Path, file_name: &str) -> bool {
        fs::canonicalize(book).ok() == fs::canonicalize(self.documents.join(file_name)).ok()
    }

    fn copy(
        &mut self,
        source: File,
        file_name: &str,
        total: u64,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, Error> {
        if total > self.free {
            return Err(Error::DeviceFull);
        }
        let target = self.documents.join(file_name);
        write(&self.documents, &target, source, total, progress).map_err(|e| self.failure(e))?;
        Ok(target)
    }

    fn install_thumbnail(&mut self, name: &str, image: &[u8]) -> Result<(), Error> {
        let target = self.thumbnails.join(name);
        fs::create_dir_all(&self.thumbnails)
            .and_then(|()| {
                let size = image.len() as u64;
                write(&self.thumbnails, &target, image, size, &mut |_, _| {})
            })
            .map_err(|e| self.failure(e))
    }
}

/// Grava como temporário na pasta e renomeia só no fim, já com os dados no
/// aparelho: depois disto ele pode ser desconectado.
fn write(
    dir: &Path,
    target: &Path,
    mut source: impl Read,
    total: u64,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<()> {
    let partial = destination::temporary(dir)?;
    let result = (|| {
        let mut file = OpenOptions::new().write(true).open(&partial)?;
        let mut buffer = vec![0; CHUNK];
        let mut done = 0;
        loop {
            let read = source.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])?;
            done += read as u64;
            progress(done, total);
        }
        file.sync_all()?;
        // O Windows não renomeia um arquivo aberto.
        drop(file);
        fs::rename(&partial, target)?;
        // O nome novo também; o Windows não abre pastas assim.
        #[cfg(unix)]
        let _ = File::open(dir).and_then(|dir| dir.sync_all());
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

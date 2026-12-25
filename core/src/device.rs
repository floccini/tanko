//! O Kindle ligado por cabo que aparece como unidade USB: onde ele está, como
//! o Livro é copiado e onde fica a miniatura da Capa.
//!
//! A cópia vai para um temporário no próprio Kindle e só no fim ganha o nome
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

/// Uma pedaço por vez, para dar para mostrar quanto já foi.
const CHUNK: usize = 1024 * 1024;

pub struct Kindle {
    documents: PathBuf,
    thumbnails: PathBuf,
    free: u64,
}

impl Kindle {
    /// O primeiro Kindle ligado: a unidade que tem `documents` e `system`.
    pub fn find(usb: &dyn Usb) -> Option<Self> {
        usb.volumes().into_iter().find_map(|Volume { root, free }| {
            let documents = root.join("documents");
            let system = root.join("system");
            (documents.is_dir() && system.is_dir()).then(|| Self {
                documents,
                thumbnails: system.join("thumbnails"),
                free,
            })
        })
    }

    pub fn is_connected(&self) -> bool {
        self.documents.is_dir()
    }

    /// Apaga o que uma cópia interrompida deixou no Kindle.
    pub fn remove_leftovers(&self) {
        destination::remove_temporaries(&self.documents);
        destination::remove_temporaries(&self.thumbnails);
    }

    /// Copia o Livro para o Kindle. Se o nome já existe, `choice` é a escolha
    /// já feita; sem ela, `ask` pergunta. `None` é "pular".
    pub fn send(
        &self,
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
        let mut target = self.documents.join(format!("{name}.{extension}"));
        if target.exists() {
            // A pasta de destino pode ser o próprio Kindle: o Livro já está lá.
            if fs::canonicalize(book).ok() == fs::canonicalize(&target).ok() {
                return Ok(Some(target));
            }
            match choice.unwrap_or_else(|| ask(&target)) {
                Choice::Skip => return Ok(None),
                Choice::KeepBoth => {
                    target = destination::free_path(&self.documents, &name, &extension);
                }
                Choice::Replace => {}
            }
        }
        if total > self.free {
            return Err(Error::DeviceFull);
        }
        write(&self.documents, &target, source, total, progress).map_err(|e| self.failure(e))?;
        Ok(Some(target))
    }

    /// Grava a miniatura que o Kindle mostra na biblioteca.
    pub fn install_thumbnail(&self, name: &str, image: &[u8]) -> Result<(), Error> {
        let target = self.thumbnails.join(name);
        fs::create_dir_all(&self.thumbnails)
            .and_then(|()| {
                let size = image.len() as u64;
                write(&self.thumbnails, &target, image, size, &mut |_, _| {})
            })
            .map_err(|e| self.failure(e))
    }

    fn failure(&self, error: io::Error) -> Error {
        if !self.is_connected() {
            return Error::DeviceDisconnected;
        }
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Error::DeviceFull,
            _ => Error::destination(error, &self.documents),
        }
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

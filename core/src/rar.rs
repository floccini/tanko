//! Leitura de RAR (RAR4 e RAR5) e CBR com o código oficial do UnRAR. Como no
//! 7z, as imagens vão para uma pasta temporária, numeradas, nunca com o nome
//! de dentro do pacote.
//!
//! Licença do UnRAR (`licencas/unrar.txt`): "UnRAR source code may be used in
//! any software to handle RAR archives without limitations free of charge, but
//! cannot be used to develop RAR (WinRAR) compatible archiver and to re-create
//! RAR compression algorithm, which is proprietary. Distribution of modified
//! UnRAR source code in separate form or as a part of other software is
//! permitted, provided that full text of this paragraph, starting from "UnRAR
//! source code" words, is included in license, or in documentation if license
//! is not available, and in source code comments of resulting package."

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use tempfile::TempDir;
use unrar::{
    Archive, VolumeInfo,
    error::{Code, UnrarError},
};

use crate::Error;

/// O UnRAR guarda o estado dos erros em uma variável global, e a Fila converte
/// vários Livros ao mesmo tempo: um de cada vez fala com ele.
static UNRAR: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    UNRAR.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Um arquivo dentro do pacote.
pub(crate) struct Entry {
    pub(crate) index: usize,
    pub(crate) name: String,
    pub(crate) encrypted: bool,
}

pub(crate) struct Rar {
    path: PathBuf,
    /// As entradas que interessam: as imagens e os `ComicInfo.xml`.
    wanted: HashSet<usize>,
    /// As que o pacote não entrega inteiras.
    broken: HashSet<usize>,
    extracted: Option<TempDir>,
}

impl Rar {
    pub(crate) fn open(path: &Path) -> Result<(Self, Vec<Entry>), Error> {
        let _one = lock();
        let listing = Archive::new(path).open_for_listing().map_err(open_error)?;
        // As outras partes não são procuradas: o Livro sairia pela metade.
        if listing.volume_info() != VolumeInfo::None {
            return Err(Error::SplitArchive);
        }
        let mut entries = Vec::new();
        for (index, header) in listing.enumerate() {
            let header = header.map_err(open_error)?;
            if header.is_file() {
                entries.push(Entry {
                    index,
                    name: header.filename.to_string_lossy().into_owned(),
                    encrypted: header.is_encrypted(),
                });
            }
        }
        let package = Self {
            path: path.to_path_buf(),
            wanted: HashSet::new(),
            broken: HashSet::new(),
            extracted: None,
        };
        Ok((package, entries))
    }

    /// Diz quais entradas serão lidas, para só elas irem ao disco.
    pub(crate) fn want(&mut self, indices: impl Iterator<Item = usize>) {
        self.wanted = indices.collect();
    }

    /// O arquivo temporário com o conteúdo da entrada `index`. `None` se ela
    /// é grande demais ou está em um trecho danificado do pacote.
    pub(crate) fn extract(&mut self, index: usize, limit: u64) -> Result<Option<PathBuf>, Error> {
        // A primeira leitura para na entrada pedida: para a miniatura, não é
        // preciso abrir o pacote inteiro.
        let first = self.extracted.is_none();
        if first {
            let dir = tempfile::Builder::new().prefix("tanko-rar-").tempdir();
            self.extracted = Some(dir.map_err(Error::write)?);
        }
        let dir = self.extracted.as_ref().expect("criada acima").path();
        let target = dir.join(index.to_string());
        let _one = lock();
        // Um erro de leitura fecha o pacote: ele é reaberto, pulando a entrada
        // com defeito, para as seguintes não serem perdidas junto.
        while !target.exists() && !self.broken.contains(&index) {
            let mut archive = Archive::new(&self.path)
                .open_for_processing()
                .map_err(open_error)?;
            let mut current = 0;
            let failed = loop {
                let Ok(Some(file)) = archive.read_header() else {
                    return Ok(None);
                };
                let path = dir.join(current.to_string());
                let take = self.wanted.contains(&current)
                    && !self.broken.contains(&current)
                    && file.entry().unpacked_size <= limit
                    && !path.exists();
                let next = if take {
                    file.read().map(|(data, next)| {
                        let saved = fs::write(&path, data).map_err(|error| {
                            let _ = fs::remove_file(&path);
                            Error::write(error)
                        });
                        (next, saved)
                    })
                } else {
                    file.skip().map(|next| (next, Ok(())))
                };
                match next {
                    Ok((next, saved)) => {
                        saved?;
                        archive = next;
                    }
                    // Se nem pular dá, nada depois daqui se recupera.
                    Err(_) if !take => return Ok(None),
                    Err(_) => break current,
                }
                if current == index && (first || path.exists()) {
                    return Ok(target.exists().then_some(target));
                }
                current += 1;
            };
            self.broken.insert(failed);
        }
        Ok(target.exists().then_some(target))
    }
}

fn open_error(error: UnrarError) -> Error {
    match error.code {
        Code::MissingPassword | Code::BadPassword => Error::PasswordProtected,
        _ => Error::unreadable(error),
    }
}

//! Leitura de 7z (e CB7). Como o 7z costuma comprimir as imagens em um bloco
//! só, sem acesso direto a cada uma, o bloco é aberto em uma pasta temporária,
//! que some junto com a Fonte aberta. Os arquivos levam o número da entrada,
//! nunca o nome de dentro do pacote.

use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
};

use sevenz_rust2::{Archive, ArchiveEntry, BlockDecoder, Password};
use tempfile::TempDir;

use crate::Error;

pub(crate) struct SevenZ {
    file: BufReader<File>,
    archive: Archive,
    /// As entradas que interessam: as imagens e os `ComicInfo.xml`.
    wanted: HashSet<usize>,
    extracted: Option<TempDir>,
}

impl SevenZ {
    pub(crate) fn open(mut file: File) -> Result<Self, Error> {
        // As senhas não são aceitas: a vazia só serve para ler o cabeçalho.
        let archive = Archive::read(&mut file, &Password::empty()).map_err(open_error)?;
        Ok(Self {
            file: BufReader::new(file),
            archive,
            wanted: HashSet::new(),
            extracted: None,
        })
    }

    /// Os arquivos do pacote: o número, o nome e se pede senha.
    pub(crate) fn files(&self) -> impl Iterator<Item = (usize, &str, bool)> {
        self.archive
            .files
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.is_directory() && !entry.is_anti_item())
            .map(|(index, entry)| (index, entry.name(), self.archive.is_file_encrypted(index)))
    }

    /// Diz quais entradas serão lidas, para só elas irem ao disco.
    pub(crate) fn want(&mut self, indices: impl Iterator<Item = usize>) {
        self.wanted = indices.collect();
    }

    /// O arquivo temporário com o conteúdo da entrada `index`. `None` se ela
    /// está vazia, grande demais ou em um trecho danificado do pacote.
    pub(crate) fn extract(&mut self, index: usize, limit: u64) -> Result<Option<PathBuf>, Error> {
        // A primeira leitura para na entrada pedida: para a miniatura, não é
        // preciso abrir o bloco inteiro.
        let first = self.extracted.is_none();
        if first {
            let dir = tempfile::Builder::new().prefix("tanko-7z-").tempdir();
            self.extracted = Some(dir.map_err(Error::write)?);
        }
        let dir = self.extracted.as_ref().expect("criada acima").path();
        let target = dir.join(index.to_string());
        if target.exists() {
            return Ok(Some(target));
        }
        let Some(block) = self.archive.stream_map.file_block_index[index] else {
            return Ok(None);
        };
        let mut next = self.archive.stream_map.block_first_file_index[block];
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let password = Password::empty();
        let decoder = BlockDecoder::new(threads, block, &self.archive, &password, &mut self.file);
        let mut full = None;
        // Um erro de leitura deixa as entradas seguintes sem arquivo, e cada
        // uma é recusada como imagem com defeito.
        let _ = decoder.for_each_entries(&mut |entry: &ArchiveEntry, data: &mut dyn Read| {
            let current = next;
            next += 1;
            if !self.wanted.contains(&current) || entry.size() > limit {
                return Ok(true);
            }
            let path = dir.join(current.to_string());
            if !path.exists() {
                save(data, &path, &mut full)?;
            }
            Ok(!(first && current == index))
        });
        match full {
            Some(error) => Err(error),
            None => Ok(target.exists().then_some(target)),
        }
    }
}

/// Grava a entrada inteira ou nada. Uma falha do disco fica em `failed`, para
/// não ser confundida com um defeito do pacote.
fn save(data: &mut dyn Read, path: &Path, failed: &mut Option<Error>) -> io::Result<()> {
    let mut bytes = Vec::new();
    data.read_to_end(&mut bytes)?;
    std::fs::write(path, bytes).map_err(|error| {
        let _ = std::fs::remove_file(path);
        let kind = error.kind();
        *failed = Some(Error::write(error));
        kind.into()
    })
}

fn open_error(error: sevenz_rust2::Error) -> Error {
    use sevenz_rust2::Error as SevenZ;
    match error {
        SevenZ::PasswordRequired | SevenZ::MaybeBadPassword(_) => Error::PasswordProtected,
        SevenZ::UnsupportedCompressionMethod(method) if method.contains("AES") => {
            Error::PasswordProtected
        }
        error => Error::unreadable(error),
    }
}

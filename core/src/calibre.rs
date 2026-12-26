//! A entrega ao Calibre pela pasta de adição automática dele. O Calibre é
//! outro programa: o app só copia o arquivo para a pasta, e nada dele vem junto.
//!
//! O Calibre apaga da pasta o que adiciona, por isso ela nunca pode ser a dos
//! Livros. Ele ignora arquivos ocultos e `.tmp`, que é como a cópia começa.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

use crate::{Error, destination};

/// Se os dois caminhos são a mesma pasta, mesmo escritos de jeitos diferentes.
pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    real(a) == real(b)
}

/// Copia os arquivos de um Livro para a pasta: entram todos ou nenhum. Um
/// arquivo com o mesmo nome, que o Calibre ainda não levou, é substituído.
pub(crate) fn deliver(files: &[PathBuf], folder: &Path) -> Result<(), Error> {
    if files
        .iter()
        .filter_map(|file| file.parent())
        .any(|parent| same_folder(parent, folder))
    {
        return Err(Error::CalibreFolderIsDestination);
    }
    if files.iter().any(|file| File::open(file).is_err()) {
        return Err(Error::BookNotFound);
    }
    destination::check(folder)?;
    let failed = |error| Error::destination(error, folder);
    let mut partials = Vec::new();
    let mut placed = Vec::new();
    let result = files
        .iter()
        .try_for_each(|file| {
            let partial = destination::temporary(folder).map_err(failed)?;
            partials.push((partial.clone(), file));
            fs::copy(file, &partial).map(drop).map_err(failed)
        })
        // Só depois de todos copiados o Calibre passa a ver algum.
        .and_then(|()| {
            partials.iter().try_for_each(|(partial, file)| {
                let name = file.file_name().ok_or(Error::BookNotFound)?;
                let target = folder.join(name);
                fs::rename(partial, &target).map_err(failed)?;
                placed.push(target);
                Ok(())
            })
        });
    if result.is_err() {
        for file in partials.iter().map(|(partial, _)| partial).chain(&placed) {
            let _ = fs::remove_file(file);
        }
    }
    result
}

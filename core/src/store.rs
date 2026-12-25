//! A Fila e os Concluídos em disco, entre uma sessão e outra.

use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, queue::Entry};

const FILE: &str = "fila.json";

#[derive(Serialize)]
struct Saved<'a> {
    books: &'a [Entry],
}

/// Cada Livro é lido sozinho: um registro estragado não leva os outros junto.
#[derive(Deserialize)]
struct Loaded {
    books: Vec<Value>,
}

/// Os Livros guardados e se algo se perdeu. Nunca falha: dados estragados não
/// podem impedir o app de abrir. O arquivo estragado é copiado para o lado,
/// porque a próxima gravação o substitui.
pub fn load(dir: &Path) -> (Vec<Entry>, bool) {
    let path = dir.join(FILE);
    let loaded = match fs::read(&path) {
        Ok(data) => serde_json::from_slice::<Loaded>(&data).ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return (Vec::new(), false),
        Err(_) => None,
    };
    let mut damaged = loaded.is_none();
    let mut ids = HashSet::new();
    let mut entries = Vec::new();
    for value in loaded.map(|l| l.books).unwrap_or_default() {
        match serde_json::from_value::<Entry>(value) {
            Ok(entry) if ids.insert(entry.id) => entries.push(entry),
            _ => damaged = true,
        }
    }
    if damaged {
        let _ = fs::copy(&path, dir.join(format!("{FILE}.corrompido")));
    }
    (entries, damaged)
}

/// Grava como temporário e renomeia só no fim.
pub fn save(dir: &Path, books: &[Entry]) -> Result<(), Error> {
    let data = serde_json::to_vec_pretty(&Saved { books }).map_err(Error::write)?;
    fs::create_dir_all(dir).map_err(Error::write)?;
    let partial = dir.join(format!("{FILE}.tmp"));
    File::create(&partial)
        .and_then(|mut file| {
            file.write_all(&data)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&partial, dir.join(FILE)))
        .map_err(Error::write)
}

//! A pasta onde os Livros são gravados, os nomes dos arquivos e o que fazer
//! quando um deles já existe.

use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::Error;

/// Deixa folga, nos 255 que o sistema aceita, para " (99).mobi".
const MAX_NAME_BYTES: usize = 200;

/// O que fazer quando o arquivo de um Livro já existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Choice {
    Replace,
    Skip,
    KeepBoth,
}

pub struct Destination {
    pub dir: PathBuf,
    /// A pasta padrão é criada quando falta. Uma pasta escolhida que sumiu não:
    /// pode ser um disco desconectado, e o usuário precisa saber.
    pub create: bool,
}

/// Começo do nome das cópias em andamento. É só nosso, para que a sobra de uma
/// interrupção possa ser apagada sem risco.
const TEMPORARY: &str = ".tanko-";

pub fn remove_temporaries(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(TEMPORARY) && name.ends_with(".tmp") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Um nome de arquivo novo e vazio, que não é de mais ninguém.
pub fn temporary(dir: &Path) -> io::Result<PathBuf> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!("{TEMPORARY}{}-{next}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

/// A pasta existe e aceita arquivos novos.
pub fn check(dir: &Path) -> Result<(), Error> {
    if !dir.is_dir() {
        return Err(Error::folder_not_found(dir));
    }
    let probe = temporary(dir).map_err(|e| Error::destination(e, dir))?;
    let _ = fs::remove_file(probe);
    Ok(())
}

/// O nome de arquivo para um título, válido no Windows.
pub fn file_name(title: &str) -> String {
    let mut name = String::new();
    for c in title.chars() {
        let c = match c {
            ':' | '/' | '\\' | '|' => '-',
            '"' => '\'',
            '<' => '(',
            '>' => ')',
            '?' | '*' => continue,
            c if c.is_control() => continue,
            c => c,
        };
        if name.len() + c.len_utf8() > MAX_NAME_BYTES {
            break;
        }
        name.push(c);
    }
    // O Windows ignora pontos e espaços no fim do nome.
    let name = name.trim_start().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "Livro".into();
    }
    if is_device(name) {
        format!("_{name}")
    } else {
        name.into()
    }
}

/// "CON", "COM1" e afins são aparelhos para o Windows, mesmo com extensão.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = |prefix| {
        stem.strip_prefix(prefix).is_some_and(|n: &str| {
            matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    };
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

/// Primeiro nome livre: "Nome (2).mobi", "Nome (3).mobi"...
pub fn free_path(dir: &Path, name: &str, extension: &str) -> PathBuf {
    let mut n = 2;
    loop {
        let path = dir.join(format!("{name} ({n}).{extension}"));
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

impl Destination {
    pub fn prepare(&self) -> Result<(), Error> {
        if self.create {
            fs::create_dir_all(&self.dir).map_err(|e| Error::destination(e, &self.dir))?;
        }
        check(&self.dir)
    }

    /// Grava como temporário na própria pasta e renomeia só no fim. `choice` é
    /// a escolha já feita; sem ela, um arquivo que apareceu nesse meio-tempo
    /// é perguntado. `None` é "pular".
    pub fn publish(
        &self,
        built: &Path,
        name: &str,
        extension: &str,
        choice: Option<Choice>,
        ask: &mut dyn FnMut(&Path) -> Choice,
    ) -> Result<Option<PathBuf>, Error> {
        let failed = |e| Error::destination(e, &self.dir);
        let partial = temporary(&self.dir).map_err(failed)?;
        let result = fs::copy(built, &partial).and_then(|_| {
            let target = self.dir.join(format!("{name}.{extension}"));
            let choice = choice.or_else(|| target.exists().then(|| ask(&target)));
            let path = match choice {
                Some(Choice::Skip) => return Ok(None),
                Some(Choice::KeepBoth) if target.exists() => free_path(&self.dir, name, extension),
                _ => target,
            };
            fs::rename(&partial, &path)?;
            Ok(Some(path))
        });
        if !matches!(result, Ok(Some(_))) {
            let _ = fs::remove_file(&partial);
        }
        result.map_err(failed)
    }
}

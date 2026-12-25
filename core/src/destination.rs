//! A pasta onde os Livros são gravados, os nomes dos arquivos e o que fazer
//! quando um deles já existe.

use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use serde::{Deserialize, Serialize};

use crate::{Error, Format};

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

/// Se `file` é uma das Partes de um Livro: "Nome (1 de 3).epub".
fn is_part(file: &str, name: &str, extension: &str) -> bool {
    let number = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    file.strip_prefix(name)
        .and_then(|rest| rest.strip_prefix(" ("))
        .and_then(|rest| rest.strip_suffix(extension))
        .and_then(|rest| rest.strip_suffix(")."))
        .and_then(|rest| rest.split_once(" de "))
        .is_some_and(|(part, total)| number(part) && number(total))
}

/// Como o sistema compara nomes de arquivo.
fn folded(name: &str) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        name.to_lowercase()
    } else {
        name.into()
    }
}

impl Destination {
    pub fn prepare(&self) -> Result<(), Error> {
        if self.create {
            fs::create_dir_all(&self.dir).map_err(|e| Error::destination(e, &self.dir))?;
        }
        check(&self.dir)
    }

    /// Os arquivos que já são o Livro `name`: o inteiro e, no EPUB, as Partes.
    pub fn existing(&self, name: &str, format: Format) -> Vec<PathBuf> {
        let extension = format.extension();
        let whole = self.dir.join(format!("{name}.{extension}"));
        let mut files = Vec::new();
        if format == Format::Epub {
            let name = folded(name);
            for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
                let file = folded(&entry.file_name().to_string_lossy());
                if is_part(&file, &name, extension) && entry.path().is_file() {
                    files.push(entry.path());
                }
            }
            files.sort();
        }
        if whole.exists() {
            files.insert(0, whole);
        }
        files
    }

    /// Primeiro nome livre: "Nome (2)", "Nome (3)"...
    fn free_name(&self, name: &str, format: Format) -> String {
        let mut n = 2;
        loop {
            let name = format!("{name} ({n})");
            if self.existing(&name, format).is_empty() {
                return name;
            }
            n += 1;
        }
    }

    /// Grava tudo como temporário na própria pasta e renomeia só no fim: ou
    /// entram todas as Partes, ou nenhuma. `choice` é a escolha já feita; sem
    /// ela, um arquivo que apareceu nesse meio-tempo é perguntado. `None` é
    /// "pular".
    pub fn publish(
        &self,
        built: &[PathBuf],
        name: &str,
        format: Format,
        choice: Option<Choice>,
        ask: &mut dyn FnMut(&Path) -> Choice,
    ) -> Result<Option<Vec<PathBuf>>, Error> {
        let failed = |e| Error::destination(e, &self.dir);
        let mut partials = Vec::new();
        let result = built
            .iter()
            .try_for_each(|file| {
                partials.push(temporary(&self.dir)?);
                fs::copy(file, &partials[partials.len() - 1]).map(drop)
            })
            .and_then(|()| {
                let existing = self.existing(name, format);
                let choice = choice.or_else(|| existing.first().map(|file| ask(file)));
                let (name, old) = match choice {
                    Some(Choice::Skip) => return Ok(None),
                    Some(Choice::KeepBoth) if !existing.is_empty() => {
                        (self.free_name(name, format), Vec::new())
                    }
                    _ => (name.to_string(), existing),
                };
                let extension = format.extension();
                let count = partials.len();
                let targets: Vec<PathBuf> = (1..=count)
                    .map(|number| {
                        self.dir.join(if count == 1 {
                            format!("{name}.{extension}")
                        } else {
                            format!("{name} ({number} de {count}).{extension}")
                        })
                    })
                    .collect();
                self.swap(&partials, &targets, &old)?;
                Ok(Some(targets))
            });
        if !matches!(result, Ok(Some(_))) {
            for partial in &partials {
                let _ = fs::remove_file(partial);
            }
        }
        result.map_err(failed)
    }

    /// Põe cada cópia no lugar dela e apaga o Livro antigo. Se uma não entrar,
    /// as que entraram saem e o antigo volta.
    fn swap(&self, partials: &[PathBuf], targets: &[PathBuf], old: &[PathBuf]) -> io::Result<()> {
        let mut aside = Vec::new();
        let mut placed = 0;
        let result = old
            .iter()
            .filter(|file| file.is_file())
            .try_for_each(|file| {
                let kept = temporary(&self.dir)?;
                fs::rename(file, &kept).inspect_err(|_| {
                    let _ = fs::remove_file(&kept);
                })?;
                aside.push((kept, file));
                Ok::<_, io::Error>(())
            })
            .and_then(|()| {
                partials
                    .iter()
                    .zip(targets)
                    .try_for_each(|(partial, target)| {
                        fs::rename(partial, target)?;
                        placed += 1;
                        Ok(())
                    })
            });
        match &result {
            Ok(()) => {
                for (kept, _) in aside {
                    let _ = fs::remove_file(kept);
                }
            }
            Err(_) => {
                for target in &targets[..placed] {
                    let _ = fs::remove_file(target);
                }
                for (kept, file) in aside {
                    let _ = fs::rename(kept, file);
                }
            }
        }
        result
    }
}

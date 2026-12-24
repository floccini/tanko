//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.

mod book;
mod converter;
mod epub;
mod error;
mod natural;
mod source;

use std::path::PathBuf;

use serde::Serialize;

pub use error::Error;
pub use source::Source;

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Command {
    /// Converte uma Fonte em um Livro.
    Convert { source: Source },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    Started { title: String },
    Progress { done: usize, total: usize },
    Completed { book: PathBuf },
    Failed { error: Error },
}

pub struct Core {
    folders: Folders,
}

impl Core {
    pub fn new(folders: Folders) -> Self {
        Self { folders }
    }

    /// Executa um comando. Toda falha chega como [`Event::Failed`].
    pub fn execute(&self, command: Command, mut on_event: impl FnMut(Event)) {
        match command {
            Command::Convert { source } => {
                let event = match self.convert(&source, &mut on_event) {
                    Ok(book) => Event::Completed { book },
                    Err(error) => Event::Failed { error },
                };
                on_event(event);
            }
        }
    }

    fn convert(&self, source: &Source, on_event: &mut dyn FnMut(Event)) -> Result<PathBuf, Error> {
        book::make(&self.folders, &converter::KindlingMobi, source, on_event)
    }
}

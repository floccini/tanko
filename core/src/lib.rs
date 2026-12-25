//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.

mod book;
mod converter;
mod epub;
mod error;
mod natural;
mod queue;
mod source;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

pub use error::Error;
use source::Source;

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
}

/// Identifica um Livro na Fila enquanto o núcleo está aberto.
pub type BookId = u64;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Põe na Fila o que foi solto ou escolhido em um mesmo gesto. Cada arquivo
    /// ou pasta é uma Fonte e vira um Livro; as imagens soltas juntas formam uma
    /// só. As Fontes entram em ordem natural.
    Add { sources: Vec<PathBuf> },
    /// Tira um Livro da Fila. Não vale para o que está sendo convertido.
    Remove { id: BookId },
    /// Converte os Livros que esperam na Fila, um de cada vez. A falha de um
    /// não impede os outros. Quem entrar durante a conversão fica para a próxima.
    ConvertQueue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    /// Também emitido quando a Fonte já esperava na Fila, com o mesmo `id`.
    Added {
        id: BookId,
        /// O arquivo ou a pasta da Fonte; a primeira imagem, se são soltas.
        source: PathBuf,
        title: String,
    },
    Removed {
        id: BookId,
    },
    Started {
        id: BookId,
    },
    Progress {
        id: BookId,
        done: usize,
        total: usize,
    },
    Completed {
        id: BookId,
        book: PathBuf,
    },
    Failed {
        id: BookId,
        error: Error,
    },
}

/// Os comandos podem chegar de várias threads: a Fila aceita mudanças enquanto
/// converte.
pub struct Core {
    folders: Folders,
    queue: Mutex<queue::Queue>,
}

/// Marca a Fila como livre ao fim da conversão, aconteça o que acontecer.
struct Run<'a>(&'a Core);

impl Drop for Run<'_> {
    fn drop(&mut self) {
        self.0.queue().running = false;
    }
}

impl Core {
    pub fn new(folders: Folders) -> Self {
        Self {
            folders,
            queue: Mutex::default(),
        }
    }

    /// Executa um comando. A falha de um Livro chega como [`Event::Failed`].
    pub fn execute(&self, command: Command, mut on_event: impl FnMut(Event)) {
        match command {
            Command::Add { mut sources } => {
                sources.sort_by(|a, b| {
                    natural::compare_paths(&a.to_string_lossy(), &b.to_string_lossy())
                });
                for source in Source::group(sources) {
                    let id = self.queue().add(&source);
                    on_event(Event::Added {
                        id,
                        title: source.title(),
                        source: source.path().to_path_buf(),
                    });
                }
            }
            Command::Remove { id } => {
                let removed = self.queue().remove(id);
                if removed {
                    on_event(Event::Removed { id });
                }
            }
            Command::ConvertQueue => self.convert_queue(&mut on_event),
        }
    }

    fn convert_queue(&self, on_event: &mut dyn FnMut(Event)) {
        let pending = {
            let mut queue = self.queue();
            if queue.running {
                return;
            }
            queue.running = true;
            queue.pending()
        };
        let _run = Run(self);
        for id in pending {
            let Some(source) = self.queue().start(id) else {
                continue;
            };
            on_event(Event::Started { id });
            let result = self.convert(id, &source, on_event);
            self.queue().finish(id, result.is_ok());
            on_event(match result {
                Ok(book) => Event::Completed { id, book },
                Err(error) => Event::Failed { id, error },
            });
        }
    }

    fn convert(
        &self,
        id: BookId,
        source: &Source,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<PathBuf, Error> {
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                source,
                &mut |done, total| on_event(Event::Progress { id, done, total }),
            )
        }))
        .unwrap_or_else(|panic| {
            Err(Error::Converter {
                detail: converter::panic_message(&*panic),
            })
        })
    }

    fn queue(&self) -> MutexGuard<'_, queue::Queue> {
        // A trava nunca cobre código que pode falhar no meio de uma mudança.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

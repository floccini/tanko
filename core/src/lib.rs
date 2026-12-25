//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.

mod book;
mod converter;
mod destination;
mod epub;
mod error;
mod natural;
mod queue;
mod settings;
mod source;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

pub use destination::Choice;
use destination::Destination;
pub use error::Error;
pub use settings::Settings;
use source::Source;

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta padrão dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
    /// Configurações, que permanecem entre sessões.
    pub data: PathBuf,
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
    /// Pede as configurações; a resposta é [`Event::Settings`].
    LoadSettings,
    /// Escolhe a pasta de destino, que fica lembrada; `None` volta à padrão.
    /// Vale a partir da próxima conversão.
    SetDestination { folder: Option<PathBuf> },
    /// Responde a um [`Event::Conflict`]. Com `apply_to_all`, a escolha vale
    /// para os próximos conflitos da mesma conversão.
    #[serde(rename_all = "camelCase")]
    ResolveConflict {
        id: BookId,
        choice: Choice,
        apply_to_all: bool,
    },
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
    /// O arquivo do Livro já existe. A conversão espera um
    /// [`Command::ResolveConflict`], que pode ser enviado de dentro de quem
    /// recebe este evento. Sem resposta, ela não continua.
    Conflict {
        id: BookId,
        book: PathBuf,
    },
    /// O usuário pulou este Livro; ele continua na Fila.
    Skipped {
        id: BookId,
    },
    Settings {
        /// A pasta onde os Livros são gravados.
        folder: PathBuf,
        /// A pasta foi escolhida pelo usuário, não é a padrão.
        custom: bool,
    },
    /// Um comando que não é sobre um Livro falhou.
    Rejected {
        error: Error,
    },
}

/// A pergunta em aberto sobre um arquivo que já existe.
#[derive(Default)]
struct Question {
    id: Option<BookId>,
    answer: Option<(Choice, bool)>,
}

/// Os comandos podem chegar de várias threads: a Fila aceita mudanças enquanto
/// converte.
pub struct Core {
    folders: Folders,
    queue: Mutex<queue::Queue>,
    question: Mutex<Question>,
    answered: Condvar,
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
            question: Mutex::default(),
            answered: Condvar::new(),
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
            Command::LoadSettings => on_event(self.settings()),
            Command::SetDestination { folder } => match self.set_destination(folder) {
                Ok(()) => on_event(self.settings()),
                Err(error) => on_event(Event::Rejected { error }),
            },
            Command::ResolveConflict {
                id,
                choice,
                apply_to_all,
            } => {
                let mut question = self.question();
                // Uma resposta atrasada, de outra pergunta, não vale.
                if question.id == Some(id) {
                    question.answer = Some((choice, apply_to_all));
                    self.answered.notify_all();
                }
            }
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
        // Lida uma vez: mudar a pasta no meio não divide a conversão.
        let destination = self.destination();
        let mut for_all = None;
        for id in pending {
            let Some(source) = self.queue().start(id) else {
                continue;
            };
            on_event(Event::Started { id });
            let result = self.convert(id, &source, &destination, &mut for_all, on_event);
            self.queue().finish(id, matches!(result, Ok(Some(_))));
            on_event(match result {
                Ok(Some(book)) => Event::Completed { id, book },
                Ok(None) => Event::Skipped { id },
                Err(error) => Event::Failed { id, error },
            });
        }
    }

    fn convert(
        &self,
        id: BookId,
        source: &Source,
        destination: &Destination,
        for_all: &mut Option<Choice>,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<Option<PathBuf>, Error> {
        // O progresso e a pergunta usam o mesmo destino dos eventos.
        let on_event = std::cell::RefCell::new(on_event);
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                destination,
                source,
                &mut |done, total| (on_event.borrow_mut())(Event::Progress { id, done, total }),
                &mut |book| {
                    for_all.unwrap_or_else(|| {
                        let (choice, apply_to_all) =
                            self.ask(id, book, &mut **on_event.borrow_mut());
                        if apply_to_all {
                            *for_all = Some(choice);
                        }
                        choice
                    })
                },
            )
        }))
        .unwrap_or_else(|panic| {
            Err(Error::Converter {
                detail: converter::panic_message(&*panic),
            })
        })
    }

    /// Faz a pergunta e espera a resposta.
    fn ask(&self, id: BookId, book: &Path, on_event: &mut dyn FnMut(Event)) -> (Choice, bool) {
        *self.question() = Question {
            id: Some(id),
            answer: None,
        };
        // Sem a trava: a resposta pode vir de dentro deste aviso.
        on_event(Event::Conflict {
            id,
            book: book.to_path_buf(),
        });
        let mut question = self
            .answered
            .wait_while(self.question(), |q| q.answer.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        question.id = None;
        question.answer.take().unwrap_or((Choice::Skip, false))
    }

    fn destination(&self) -> Destination {
        match settings::load(&self.folders.data).destination {
            Some(dir) => Destination { dir, create: false },
            None => Destination {
                dir: self.folders.books.clone(),
                create: true,
            },
        }
    }

    fn settings(&self) -> Event {
        let destination = self.destination();
        Event::Settings {
            custom: !destination.create,
            folder: destination.dir,
        }
    }

    fn set_destination(&self, folder: Option<PathBuf>) -> Result<(), Error> {
        if let Some(folder) = &folder {
            destination::check(folder)?;
        }
        let mut settings = settings::load(&self.folders.data);
        settings.destination = folder;
        settings::save(&self.folders.data, &settings)
    }

    fn question(&self) -> MutexGuard<'_, Question> {
        self.question.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn queue(&self) -> MutexGuard<'_, queue::Queue> {
        // A trava nunca cobre código que pode falhar no meio de uma mudança.
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

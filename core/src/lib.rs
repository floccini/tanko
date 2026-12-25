//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.
//!
//! A Fila e os Concluídos são gravados a cada mudança; [`Command::Restore`] os
//! traz de volta.

mod book;
mod converter;
mod epub;
mod error;
mod format;
mod natural;
mod queue;
mod settings;
mod source;
mod store;

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

pub use error::Error;
pub use format::Format;
pub use settings::Settings;
use source::Source;

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
    /// Dados do app que ficam entre uma sessão e outra.
    pub data: PathBuf,
}

/// Identifica um Livro na Fila ou nos Concluídos, também depois de reabrir.
pub type BookId = u64;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Command {
    /// Traz de volta a sessão anterior, um Livro por vez, e apaga as sobras de
    /// uma conversão interrompida. Nada é convertido sozinho.
    Restore,
    /// Põe na Fila o que foi solto ou escolhido em um mesmo gesto. Cada arquivo
    /// ou pasta é uma Fonte e vira um Livro; as imagens soltas juntas formam uma
    /// só. As Fontes entram em ordem natural.
    Add { sources: Vec<PathBuf> },
    /// Tira um Livro da Fila ou dos Concluídos. Não vale para o que está sendo
    /// convertido. Nenhum arquivo é apagado.
    Remove { id: BookId },
    /// Esvazia os Concluídos. Nenhum arquivo é apagado.
    ClearDone,
    /// Aponta onde está agora a Fonte de um Livro que mudou de lugar. Vários
    /// caminhos são as imagens soltas de uma mesma Fonte.
    Locate { id: BookId, sources: Vec<PathBuf> },
    /// Converte os Livros que esperam na Fila, um de cada vez. A falha de um
    /// não impede os outros. Quem entrar durante a conversão fica para a próxima.
    ConvertQueue { format: Format },
    /// Pede as configurações guardadas.
    LoadSettings,
    /// Lembra o Formato escolhido.
    SetFormat { format: Format },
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
    /// A Fonte do Livro mudou; ele volta a esperar na Fila.
    Located {
        id: BookId,
        source: PathBuf,
        title: String,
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
        /// Preenchido quando o Livro é um EPUB.
        #[serde(rename = "sendToKindle")]
        send_to_kindle: Option<SendToKindle>,
    },
    Failed {
        id: BookId,
        error: Error,
    },
    /// Parte dos dados guardados estava estragada e não voltou.
    SavedDataDamaged,
    /// A mudança na Fila vale agora, mas não vai sobreviver ao fechamento.
    NotSaved {
        error: Error,
    },
    Settings {
        settings: Settings,
    },
    /// A escolha vale agora, mas não ficou guardada.
    SettingsNotSaved {
        error: Error,
    },
}

/// Se a página do Send to Kindle aceita o EPUB gerado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SendToKindle {
    Accepted,
    TooLarge,
}

/// Limite por arquivo da página. Em milhões de bytes, a leitura mais cautelosa
/// de "200 MB".
const SEND_TO_KINDLE_LIMIT: u64 = 200 * 1000 * 1000;

/// `None` quando o Livro não é um EPUB. Se o tamanho não puder ser lido, o
/// Livro continua pronto e quem decide é a própria página.
fn send_to_kindle(book: &Path, format: Format) -> Option<SendToKindle> {
    (format == Format::Epub).then(|| {
        if book
            .metadata()
            .is_ok_and(|m| m.len() > SEND_TO_KINDLE_LIMIT)
        {
            SendToKindle::TooLarge
        } else {
            SendToKindle::Accepted
        }
    })
}

/// Os comandos podem chegar de várias threads: a Fila aceita mudanças enquanto
/// converte.
pub struct Core {
    folders: Folders,
    queue: Mutex<queue::Queue>,
    damaged: bool,
    saving: Mutex<()>,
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
        let (entries, damaged) = store::load(&folders.data);
        Self {
            folders,
            queue: Mutex::new(queue::Queue::restored(entries)),
            damaged,
            saving: Mutex::default(),
        }
    }

    /// Executa um comando. A falha de um Livro chega como [`Event::Failed`].
    pub fn execute(&self, command: Command, mut on_event: impl FnMut(Event)) {
        match command {
            Command::Restore => self.restore(&mut on_event),
            Command::Add { mut sources } => {
                sources.sort_by(|a, b| {
                    natural::compare_paths(&a.to_string_lossy(), &b.to_string_lossy())
                });
                for source in Source::group(sources) {
                    let (entry, saved) = self.change(|queue| queue.add(&source));
                    on_event(Event::Added {
                        id: entry.id,
                        source: entry.source.path().to_path_buf(),
                        title: entry.title,
                    });
                    report(saved, &mut on_event);
                }
            }
            Command::Remove { id } => {
                let (removed, saved) = self.change(|queue| queue.remove(id));
                if removed {
                    on_event(Event::Removed { id });
                }
                report(saved, &mut on_event);
            }
            Command::ClearDone => {
                let (ids, saved) = self.change(queue::Queue::clear_done);
                for id in ids {
                    on_event(Event::Removed { id });
                }
                report(saved, &mut on_event);
            }
            Command::Locate { id, sources } => {
                let Some(source) = Source::group(sources).into_iter().next() else {
                    return;
                };
                let (located, saved) = self.change(|queue| queue.locate(id, &source));
                match located {
                    Some(queue::Located::Moved(entry)) => on_event(Event::Located {
                        id,
                        source: entry.source.path().to_path_buf(),
                        title: entry.title,
                    }),
                    Some(queue::Located::Duplicate) => on_event(Event::Removed { id }),
                    None => {}
                }
                report(saved, &mut on_event);
            }
            Command::ConvertQueue { format } => self.convert_queue(format, &mut on_event),
            Command::LoadSettings => on_event(Event::Settings {
                settings: settings::load(&self.folders.data),
            }),
            Command::SetFormat { format } => on_event(self.set_format(format)),
        }
    }

    fn restore(&self, on_event: &mut dyn FnMut(Event)) {
        let entries = {
            let queue = self.queue();
            // Durante uma conversão, o que está no disco não é sobra.
            if !queue.running {
                book::remove_leftovers(&self.folders);
            }
            queue.entries().to_vec()
        };
        if self.damaged {
            on_event(Event::SavedDataDamaged);
        }
        for entry in entries {
            let id = entry.id;
            // A Fonte pode ter sumido, ou voltado, desde a última sessão.
            let error = match entry.error {
                _ if entry.book.is_none() && !entry.source.exists() => Some(Error::SourceNotFound),
                Some(Error::SourceNotFound) => None,
                error => error,
            };
            on_event(Event::Added {
                id,
                source: entry.source.path().to_path_buf(),
                title: entry.title,
            });
            if let Some(book) = entry.book {
                on_event(Event::Completed {
                    id,
                    book,
                    send_to_kindle: entry.send_to_kindle,
                });
            } else if let Some(error) = error {
                on_event(Event::Failed { id, error });
            }
        }
    }

    /// Muda a Fila e grava, sem deixar outra mudança entrar no meio.
    fn change<T>(&self, change: impl FnOnce(&mut queue::Queue) -> T) -> (T, Result<(), Error>) {
        let mut queue = self.queue();
        let result = change(&mut queue);
        let saved = store::save(&self.folders.data, queue.entries());
        (result, saved)
    }

    fn set_format(&self, format: Format) -> Event {
        // Uma gravação de cada vez, para uma não desfazer a outra.
        let _saving = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = settings::load(&self.folders.data);
        settings.format = format;
        match settings::save(&self.folders.data, &settings) {
            Ok(()) => Event::Settings { settings },
            Err(error) => Event::SettingsNotSaved { error },
        }
    }

    fn convert_queue(&self, format: Format, on_event: &mut dyn FnMut(Event)) {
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
            let Some(entry) = self.queue().start(id) else {
                continue;
            };
            on_event(Event::Started { id });
            let result = self
                .convert(id, &entry.source, format, on_event)
                .map(|book| queue::Done {
                    send_to_kindle: send_to_kindle(&book, format),
                    book,
                });
            let ((), saved) = self.change(|queue| queue.finish(id, &result));
            on_event(match result {
                Ok(queue::Done {
                    book,
                    send_to_kindle,
                }) => Event::Completed {
                    id,
                    book,
                    send_to_kindle,
                },
                Err(error) => Event::Failed { id, error },
            });
            report(saved, on_event);
        }
    }

    fn convert(
        &self,
        id: BookId,
        source: &Source,
        format: Format,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<PathBuf, Error> {
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                source,
                format,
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

fn report(saved: Result<(), Error>, on_event: &mut dyn FnMut(Event)) {
    if let Err(error) = saved {
        on_event(Event::NotSaved { error });
    }
}

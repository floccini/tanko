//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.

mod book;
mod converter;
mod epub;
mod error;
mod format;
mod natural;
mod queue;
mod settings;
mod source;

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
    ConvertQueue { format: Format },
    /// Converte um Livro da Fila sem as imagens corrompidas, no Formato
    /// pedido. Havendo uma conversão em andamento, ele entra no fim dela.
    ConvertAnyway { id: BookId, format: Format },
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
    /// O Livro voltou a esperar a vez, a pedido de [`Command::ConvertAnyway`].
    Waiting {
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
        /// Imagens que ficaram de fora: o Livro tem Páginas faltando.
        missing: Vec<String>,
        /// Preenchido quando o Livro é um EPUB.
        #[serde(rename = "sendToKindle")]
        send_to_kindle: Option<SendToKindle>,
    },
    Failed {
        id: BookId,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
    saving: Mutex<()>,
}

/// Libera a Fila se a conversão for interrompida por um pânico.
struct Run<'a>(&'a Core);

impl Drop for Run<'_> {
    fn drop(&mut self) {
        // No fim normal, `Queue::next` já a liberou, e outra conversão pode
        // ter começado desde então.
        if std::thread::panicking() {
            self.0.queue().abort();
        }
    }
}

impl Core {
    pub fn new(folders: Folders) -> Self {
        Self {
            folders,
            queue: Mutex::default(),
            saving: Mutex::default(),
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
            Command::ConvertQueue { format } => {
                let ours = self.queue().run_pending(format);
                if ours {
                    self.run(&mut on_event);
                }
            }
            Command::ConvertAnyway { id, format } => {
                if !self.queue().is_pending(id) {
                    return;
                }
                // Antes de entrar na conversão, para não chegar depois do início.
                on_event(Event::Waiting { id });
                let ours = self.queue().run_anyway(id, format);
                if ours {
                    self.run(&mut on_event);
                }
            }
            Command::LoadSettings => on_event(Event::Settings {
                settings: settings::load(&self.folders.data),
            }),
            Command::SetFormat { format } => on_event(self.set_format(format)),
        }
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

    /// Converte os Livros da conversão aberta na Fila, até acabarem.
    fn run(&self, on_event: &mut dyn FnMut(Event)) {
        let _run = Run(self);
        loop {
            let Some(next) = self.queue().next() else {
                break;
            };
            let id = next.id;
            on_event(Event::Started { id });
            let result = self.convert(&next, on_event);
            self.queue().finish(id, result.is_ok());
            on_event(match result {
                Ok(book::Made { path, missing }) => Event::Completed {
                    id,
                    send_to_kindle: send_to_kindle(&path, next.format),
                    book: path,
                    missing,
                },
                Err(error) => Event::Failed { id, error },
            });
        }
    }

    fn convert(
        &self,
        next: &queue::Next,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<book::Made, Error> {
        let id = next.id;
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                &next.source,
                next.format,
                next.skip_corrupt,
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

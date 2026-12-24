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
mod settings;
mod source;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use error::Error;
pub use format::Format;
pub use settings::Settings;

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

#[derive(Debug, Clone)]
pub enum Command {
    /// Converte uma Fonte em um Livro.
    Convert { source: PathBuf, format: Format },
    /// Pede as configurações guardadas.
    LoadSettings,
    /// Lembra o Formato escolhido.
    SetFormat { format: Format },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    Started {
        title: String,
    },
    Progress {
        done: usize,
        total: usize,
    },
    Completed {
        book: PathBuf,
        /// Preenchido quando o Livro é um EPUB.
        #[serde(rename = "sendToKindle")]
        send_to_kindle: Option<SendToKindle>,
    },
    Settings {
        settings: Settings,
    },
    Failed {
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

pub struct Core {
    folders: Folders,
}

impl Core {
    pub fn new(folders: Folders) -> Self {
        Self { folders }
    }

    /// Executa um comando. Toda falha chega como [`Event::Failed`].
    pub fn execute(&self, command: Command, mut on_event: impl FnMut(Event)) {
        let result = match command {
            Command::Convert { source, format } => self.convert(&source, format, &mut on_event),
            Command::LoadSettings => Ok(Event::Settings {
                settings: settings::load(&self.folders.data),
            }),
            Command::SetFormat { format } => self.set_format(format),
        };
        on_event(result.unwrap_or_else(|error| Event::Failed { error }));
    }

    fn set_format(&self, format: Format) -> Result<Event, Error> {
        let mut settings = settings::load(&self.folders.data);
        settings.format = format;
        settings::save(&self.folders.data, &settings)?;
        Ok(Event::Settings { settings })
    }

    fn convert(
        &self,
        source: &Path,
        format: Format,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<Event, Error> {
        let book = book::make(
            &self.folders,
            &converter::KindlingMobi,
            source,
            format,
            on_event,
        )?;
        let send_to_kindle = match format {
            Format::Epub => {
                let size = book.metadata().map_err(Error::write)?.len();
                Some(if size > SEND_TO_KINDLE_LIMIT {
                    SendToKindle::TooLarge
                } else {
                    SendToKindle::Accepted
                })
            }
            Format::Mobi | Format::Azw3 => None,
        };
        Ok(Event::Completed {
            book,
            send_to_kindle,
        })
    }
}

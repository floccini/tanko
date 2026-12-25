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
mod page;
mod profile;
mod queue;
mod reading;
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
pub use profile::Profile;
pub use reading::{DoublePages, ReadingDirection};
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
    /// Converte os Livros que esperam na Fila, um de cada vez, com o Perfil
    /// escolhido. A falha de um não impede os outros. Quem entrar durante a
    /// conversão fica para a próxima.
    ConvertQueue { format: Format },
    /// Pede as configurações guardadas.
    LoadSettings,
    /// Lembra o Formato escolhido.
    SetFormat { format: Format },
    /// Lembra o Sentido de leitura, que vale para o Livro inteiro.
    SetReadingDirection { direction: ReadingDirection },
    /// Lembra o tratamento das Páginas duplas.
    #[serde(rename_all = "camelCase")]
    SetDoublePages { double_pages: DoublePages },
    /// Pede os Perfis; a resposta é [`Event::Profiles`].
    ListProfiles,
    /// Escolhe o Perfil, que fica lembrado. Responde com [`Event::Profiles`].
    SelectProfile { id: String },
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
        /// Preenchido quando o Livro é um EPUB.
        #[serde(rename = "sendToKindle")]
        send_to_kindle: Option<SendToKindle>,
    },
    Failed {
        id: BookId,
        error: Error,
    },
    Profiles {
        profiles: Vec<Profile>,
        selected: String,
    },
    /// Um comando que não é de um Livro não pôde ser cumprido.
    Rejected {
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
            Command::ConvertQueue { format } => self.convert_queue(format, &mut on_event),
            Command::LoadSettings => on_event(Event::Settings {
                settings: settings::load(&self.folders.data),
            }),
            Command::SetFormat { format } => on_event(self.set_format(format)),
            Command::SetReadingDirection { direction } => {
                on_event(self.choose(|settings| settings.reading_direction = direction));
            }
            Command::SetDoublePages { double_pages } => {
                on_event(self.choose(|settings| settings.double_pages = double_pages));
            }
            Command::ListProfiles => on_event(self.profiles()),
            Command::SelectProfile { id } => on_event(match self.select_profile(id) {
                Ok(()) => self.profiles(),
                Err(error) => Event::Rejected { error },
            }),
        }
    }

    /// Grava uma mudança nas configurações e devolve como ficaram.
    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> (Settings, Result<(), Error>) {
        // Uma gravação de cada vez, para uma não desfazer a outra.
        let _saving = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = settings::load(&self.folders.data);
        change(&mut settings);
        let saved = settings::save(&self.folders.data, &settings);
        (settings, saved)
    }

    fn set_format(&self, format: Format) -> Event {
        match self.update_settings(|settings| settings.format = format) {
            (settings, Ok(())) => Event::Settings { settings },
            (_, Err(error)) => Event::SettingsNotSaved { error },
        }
    }

    /// Para as escolhas que a conversão lê do disco: sem gravar, não valem.
    fn choose(&self, change: impl FnOnce(&mut Settings)) -> Event {
        match self.update_settings(change) {
            (settings, Ok(())) => Event::Settings { settings },
            (_, Err(error)) => Event::Rejected { error },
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
        // As mesmas escolhas para a Fila inteira.
        let settings = settings::load(&self.folders.data);
        let options = book::Options {
            profile: self.selected_profile(),
            format,
            direction: settings.reading_direction,
            double_pages: settings.double_pages,
        };
        for id in pending {
            let Some(source) = self.queue().start(id) else {
                continue;
            };
            on_event(Event::Started { id });
            let result = self.convert(id, &source, &options, on_event);
            self.queue().finish(id, result.is_ok());
            on_event(match result {
                Ok(book) => Event::Completed {
                    id,
                    send_to_kindle: send_to_kindle(&book, format),
                    book,
                },
                Err(error) => Event::Failed { id, error },
            });
        }
    }

    fn convert(
        &self,
        id: BookId,
        source: &Source,
        options: &book::Options,
        on_event: &mut dyn FnMut(Event),
    ) -> Result<PathBuf, Error> {
        // Um pânico ao ler uma Fonte estranha é falha só deste Livro.
        catch_unwind(AssertUnwindSafe(|| {
            book::make(
                &self.folders,
                &converter::KindlingMobi,
                source,
                options,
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

    /// Um Perfil que deixou de existir vale como o padrão.
    fn selected_profile(&self) -> &'static Profile {
        profile::find(&settings::load(&self.folders.data).profile).unwrap_or_else(profile::default)
    }

    fn profiles(&self) -> Event {
        Event::Profiles {
            profiles: profile::PROFILES.to_vec(),
            selected: self.selected_profile().id.into(),
        }
    }

    fn select_profile(&self, id: String) -> Result<(), Error> {
        if profile::find(&id).is_none() {
            return Err(Error::UnknownProfile { name: id });
        }
        self.update_settings(|settings| settings.profile = id).1
    }
}

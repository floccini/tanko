//! Núcleo do Tankō: todo o comportamento que não é tela.
//!
//! A interface pública são os [`Command`]s recebidos e os [`Event`]s emitidos.
//! As pastas são informadas por quem usa o núcleo.

mod book;
mod converter;
mod epub;
mod error;
mod natural;
mod page;
mod profile;
mod settings;
mod source;

use std::path::{Path, PathBuf};

use serde::Serialize;

pub use error::Error;
pub use profile::Profile;
use settings::Settings;

/// Onde o núcleo grava.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Pasta dos Livros prontos.
    pub books: PathBuf,
    /// Área de trabalho, para arquivos intermediários.
    pub work: PathBuf,
    /// Configurações, que permanecem entre sessões.
    pub data: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Command {
    /// Converte uma Fonte em um Livro, com o Perfil escolhido.
    Convert { source: PathBuf },
    /// Pede os Perfis; a resposta é [`Event::Profiles`].
    ListProfiles,
    /// Escolhe o Perfil, que fica lembrado. Responde com [`Event::Profiles`].
    SelectProfile { id: String },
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
    },
    Failed {
        error: Error,
    },
    Profiles {
        profiles: Vec<Profile>,
        selected: String,
    },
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
            Command::ListProfiles => on_event(self.profiles()),
            Command::SelectProfile { id } => {
                let event = match self.select_profile(id) {
                    Ok(()) => self.profiles(),
                    Err(error) => Event::Failed { error },
                };
                on_event(event);
            }
        }
    }

    fn convert(&self, source: &Path, on_event: &mut dyn FnMut(Event)) -> Result<PathBuf, Error> {
        book::make(
            &self.folders,
            &converter::KindlingMobi,
            source,
            self.selected_profile(),
            on_event,
        )
    }

    /// Um Perfil que deixou de existir vale como o padrão.
    fn selected_profile(&self) -> &'static Profile {
        profile::find(&Settings::load(&self.folders.data).profile).unwrap_or_else(profile::default)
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
        let mut settings = Settings::load(&self.folders.data);
        settings.profile = id;
        settings.save(&self.folders.data)
    }
}

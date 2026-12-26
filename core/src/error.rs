use std::{io, path::Path};

use serde::{Deserialize, Serialize};

/// Por que um Livro não foi gerado. Os textos para o usuário ficam nas cascas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Error {
    SourceNotFound,
    UnsupportedSource,
    UnreadableSource {
        detail: String,
    },
    PasswordProtected,
    /// Protegido por DRM, que o app não remove.
    DrmProtected,
    /// Um EPUB ou PDF com uma página que não é só uma imagem.
    PageNotImage {
        /// Qual é: a posição na ordem de leitura e o arquivo interno.
        page: String,
    },
    /// Um pacote dividido em partes.
    SplitArchive,
    NoImages,
    UnsupportedImage {
        name: String,
    },
    /// Imagens que não puderam ser lidas. O usuário pode converter sem elas.
    CorruptImages {
        names: Vec<String>,
    },
    /// Nenhuma imagem da Fonte pôde ser lida, então não há o que converter.
    NoReadableImages {
        names: Vec<String>,
    },
    /// A pasta de destino não existe.
    FolderNotFound {
        folder: String,
    },
    /// A pasta, ou o arquivo a substituir, não aceita gravação.
    FolderDenied {
        folder: String,
    },
    DiskFull,
    /// Não há Kindle ligado por cabo.
    NoKindle,
    /// O Kindle foi desconectado no meio da cópia.
    DeviceDisconnected,
    /// O Livro não cabe no Kindle.
    DeviceFull,
    /// Outro programa (o gerenciador de arquivos, em geral) está usando o
    /// Kindle MTP.
    DeviceBusy,
    /// O sistema não deixa o app abrir o Kindle MTP (no Linux, regras do udev).
    DeviceDenied,
    /// O Kindle MTP ainda não mostra os arquivos, como quando está bloqueado.
    DeviceLocked,
    /// Outra falha do Kindle MTP.
    DeviceFailed {
        detail: String,
    },
    /// O arquivo do Livro pronto não está mais onde foi gravado.
    BookNotFound,
    /// Ainda não foi escolhida a pasta de adição automática do Calibre.
    NoCalibreFolder,
    /// A pasta do Calibre é a dos Livros, e o Calibre apaga o que adiciona.
    CalibreFolderIsDestination,
    Write {
        detail: String,
    },
    Converter {
        detail: String,
    },
    UnknownProfile {
        name: String,
    },
}

impl Error {
    pub(crate) fn corrupt(name: &str) -> Self {
        Self::CorruptImages {
            names: vec![name.to_string()],
        }
    }

    pub(crate) fn write(error: impl Into<io::Error>) -> Self {
        let error = error.into();
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::DiskFull,
            _ => Self::Write {
                detail: error.to_string(),
            },
        }
    }

    /// Uma falha ao gravar na pasta de destino.
    pub(crate) fn destination(error: io::Error, folder: &Path) -> Self {
        // No Windows, 32 é "o arquivo está aberto em outro programa".
        let in_use = cfg!(windows) && error.raw_os_error() == Some(32);
        match error.kind() {
            io::ErrorKind::NotFound => Self::folder_not_found(folder),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                Self::folder_denied(folder)
            }
            _ if in_use => Self::folder_denied(folder),
            _ => Self::write(error),
        }
    }

    pub(crate) fn folder_not_found(folder: &Path) -> Self {
        Self::FolderNotFound {
            folder: folder.display().to_string(),
        }
    }

    fn folder_denied(folder: &Path) -> Self {
        Self::FolderDenied {
            folder: folder.display().to_string(),
        }
    }

    pub(crate) fn unreadable(error: impl std::fmt::Display) -> Self {
        Self::UnreadableSource {
            detail: error.to_string(),
        }
    }
}

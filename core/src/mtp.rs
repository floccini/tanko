//! O Kindle que usa MTP (os de 2024 em diante): não vira uma unidade do
//! sistema, então o app conversa direto com ele pelo cabo, ou pelo driver do
//! próprio Windows.
//!
//! O MTP não troca um arquivo por outro de uma vez. A cópia vai com um nome
//! temporário e só no fim ganha o nome do Livro; se o aparelho não aceitar
//! isso, vai direto com o nome, e o que falhar pelo meio é apagado.

use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use bytes::Bytes;
use futures::executor::block_on;
use mtp_rs::{
    MtpDevice, MtpDeviceInfo, NewObjectInfo, ObjectHandle, ObjectInfo, Storage, UploadPacing,
};

use crate::{
    Error,
    destination::{is_temporary, temporary_name},
    device::{CHUNK, Kindle},
};

/// Fabricante e produto do Kindle MTP no USB. Ele não se anuncia como MTP, e
/// no Windows só é achado por estes números.
const KNOWN: [(u16, u16); 1] = [(0x1949, 0x9981)];

/// Entre os aparelhos MTP (celulares, câmeras, tablets Fire), os Kindles.
fn is_kindle(device: &MtpDeviceInfo) -> bool {
    let product = device.product.as_deref().unwrap_or_default();
    KNOWN.contains(&(device.vendor_id, device.product_id))
        || device.manufacturer.as_deref() == Some("Amazon")
            && product.contains("Kindle")
            && !product.contains("Fire")
}

/// De onde vem a lista dos aparelhos MTP no cabo. Os testes dizem a deles, com
/// o aparelho virtual do `mtp-rs`.
pub trait Mtp: Send + Sync {
    fn devices(&self) -> Vec<MtpDeviceInfo>;
}

/// Os aparelhos que o sistema vê no USB.
pub struct Plugged;

impl Mtp for Plugged {
    fn devices(&self) -> Vec<MtpDeviceInfo> {
        MtpDevice::list_devices_with_known(&KNOWN).unwrap_or_default()
    }
}

fn find(mtp: &dyn Mtp) -> Option<MtpDeviceInfo> {
    mtp.devices().into_iter().find(is_kindle)
}

/// Só olha a lista do USB: não disputa o aparelho com ninguém.
pub fn connected(mtp: &dyn Mtp) -> bool {
    find(mtp).is_some()
}

struct Item {
    name: String,
    handle: ObjectHandle,
    size: u64,
}

impl From<ObjectInfo> for Item {
    fn from(object: ObjectInfo) -> Self {
        Self {
            name: object.filename,
            handle: object.handle,
            size: object.size,
        }
    }
}

pub struct Device<'a> {
    mtp: &'a dyn Mtp,
    location: u64,
    storage: Storage,
    session: MtpDevice,
    documents: ObjectHandle,
    /// O que há em `documents`, lido uma vez por envio.
    books: Vec<Item>,
    system: Option<ObjectHandle>,
}

impl<'a> Device<'a> {
    pub fn open(mtp: &'a dyn Mtp) -> Result<Self, Error> {
        let found = find(mtp).ok_or(Error::NoKindle)?;
        let session = connect(found.location_id)?;
        for storage in block_on(session.storages()).map_err(failure)? {
            let root = block_on(storage.list_objects(None)).map_err(failure)?;
            let folder = |name: &str| {
                root.iter()
                    .find(|object| object.is_folder() && object.filename == name)
                    .map(|object| object.handle)
            };
            // Um tablet também tem pastas de documentos, mas tem a do Android.
            let (Some(documents), None) = (folder("documents"), folder("Android")) else {
                continue;
            };
            let system = folder("system");
            let books = list(&storage, documents)?;
            return Ok(Self {
                mtp,
                location: found.location_id,
                storage,
                session,
                documents,
                books,
                system,
            });
        }
        Err(Error::DeviceLocked)
    }

    fn book(&self, name: &str) -> Option<usize> {
        // O Kindle não distingue maiúsculas nos nomes.
        let name = name.to_lowercase();
        self.books
            .iter()
            .position(|item| item.name.to_lowercase() == name)
    }

    fn present(&self) -> bool {
        let all = self.mtp.devices();
        all.iter().any(|d| d.location_id == self.location)
    }

    /// Uma falha no meio do envio: com o cabo fora, é isso que importa dizer.
    fn explain(&self, error: mtp_rs::Error) -> Error {
        if self.present() {
            failure(error)
        } else {
            Error::DeviceDisconnected
        }
    }

    /// Envia um arquivo novo para a pasta; se falhar, não deixa nada.
    fn upload(
        &self,
        folder: ObjectHandle,
        name: &str,
        mut source: impl Read,
        total: u64,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<ObjectHandle, Error> {
        let mut upload = block_on(self.storage.start_upload(
            Some(folder),
            NewObjectInfo::file(name, total),
            UploadPacing::HeldOpen,
        ))
        .map_err(|e| self.discard(e.partial, e.source))?;
        let mut buffer = vec![0; CHUNK];
        let mut done = 0;
        loop {
            let read = match source.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) => {
                    let partial = block_on(upload.cancel());
                    self.remove(partial);
                    return Err(Error::write(error));
                }
            };
            block_on(upload.write_chunk(Bytes::copy_from_slice(&buffer[..read])))
                .map_err(|e| self.discard(e.partial, e.source))?;
            done += read as u64;
            progress(done, total);
        }
        block_on(upload.finish()).map_err(|e| self.discard(e.partial, e.source))
    }

    fn remove(&self, object: Option<ObjectHandle>) {
        if let Some(object) = object {
            let _ = block_on(self.storage.delete(object));
        }
    }

    fn discard(&self, partial: Option<ObjectHandle>, error: mtp_rs::Error) -> Error {
        self.remove(partial);
        self.explain(error)
    }

    fn delete_book(&mut self, index: usize) -> Result<(), Error> {
        block_on(self.storage.delete(self.books[index].handle)).map_err(|e| self.explain(e))?;
        self.books.remove(index);
        Ok(())
    }

    fn folder(&self, parent: ObjectHandle, name: &str) -> Result<ObjectHandle, Error> {
        let found = list(&self.storage, parent)?
            .into_iter()
            .find(|item| item.name == name);
        match found {
            Some(item) => Ok(item.handle),
            None => block_on(self.storage.create_folder(Some(parent), name))
                .map_err(|e| self.explain(e)),
        }
    }
}

impl Kindle for Device<'_> {
    fn refresh(&mut self) -> bool {
        self.present() && block_on(self.storage.refresh()).is_ok()
    }

    fn remove_leftovers(&mut self) {
        let storage = &self.storage;
        self.books.retain(|item| {
            !is_temporary(&item.name) || block_on(storage.delete(item.handle)).is_err()
        });
    }

    fn existing(&self, file_name: &str) -> Option<PathBuf> {
        let item = &self.books[self.book(file_name)?];
        Some(Path::new("documents").join(&item.name))
    }

    fn copy(
        &mut self,
        mut source: File,
        file_name: &str,
        total: u64,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<PathBuf, Error> {
        let free = self.storage.info().free_space;
        let old = self.book(file_name);
        if total > free.saturating_add(old.map_or(0, |i| self.books[i].size)) {
            return Err(Error::DeviceFull);
        }
        let documents = self.documents;
        // O antigo só sai antes da hora se faltar espaço para os dois.
        if let Some(index) = old
            && total > free
        {
            self.delete_book(index)?;
        }
        let mut uploaded = false;
        if self.session.supports_rename() {
            let temporary = temporary_name();
            match self.upload(documents, &temporary, &mut source, total, progress) {
                Ok(handle) => {
                    if let Some(index) = self.book(file_name) {
                        self.delete_book(index).inspect_err(|_| {
                            self.remove(Some(handle));
                        })?;
                    }
                    if block_on(self.storage.rename(handle, file_name)).is_ok() {
                        uploaded = true;
                        self.books.push(Item {
                            name: file_name.into(),
                            handle,
                            size: total,
                        });
                    } else {
                        self.remove(Some(handle));
                    }
                }
                // Sem cabo ou sem espaço, tentar de outro jeito não adianta.
                Err(error @ (Error::DeviceDisconnected | Error::DeviceFull)) => return Err(error),
                Err(_) => {}
            }
            if !uploaded {
                std::io::Seek::rewind(&mut source).map_err(Error::write)?;
            }
        }
        if !uploaded {
            if let Some(index) = self.book(file_name) {
                self.delete_book(index)?;
            }
            let handle = self.upload(documents, file_name, source, total, progress)?;
            self.books.push(Item {
                name: file_name.into(),
                handle,
                size: total,
            });
        }
        Ok(Path::new("documents").join(file_name))
    }

    fn install_thumbnail(&mut self, name: &str, image: &[u8]) -> Result<(), Error> {
        // Sem a pasta do sistema à vista, o Livro fica sem a miniatura.
        let system = self.system.ok_or(Error::DeviceLocked)?;
        let thumbnails = self.folder(system, "thumbnails")?;
        for item in list(&self.storage, thumbnails)? {
            if item.name == name || is_temporary(&item.name) {
                block_on(self.storage.delete(item.handle)).map_err(|e| self.explain(e))?;
            }
        }
        let size = image.len() as u64;
        self.upload(thumbnails, name, image, size, &mut |_, _| {})
            .map(drop)
    }
}

impl Drop for Device<'_> {
    fn drop(&mut self) {
        let session = self.session.clone();
        let _ = block_on(session.close());
    }
}

fn list(storage: &Storage, folder: ObjectHandle) -> Result<Vec<Item>, Error> {
    let objects = block_on(storage.list_objects(Some(folder))).map_err(failure)?;
    Ok(objects.into_iter().map(Item::from).collect())
}

/// Abre o aparelho; no Linux, tirando-o antes do gerenciador de arquivos se for
/// preciso.
fn connect(location: u64) -> Result<MtpDevice, Error> {
    let open = || {
        block_on(
            MtpDevice::builder()
                .known_devices(&KNOWN)
                .open_by_location(location),
        )
    };
    let result = open();
    #[cfg(target_os = "linux")]
    let result = match result {
        Err(mtp_rs::Error::ExclusiveAccess) if gvfs::release() => {
            // O gvfs larga o aparelho um instante depois de desmontar.
            (0..10)
                .map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    open()
                })
                .find(|r| !matches!(r, Err(mtp_rs::Error::ExclusiveAccess)))
                .unwrap_or(Err(mtp_rs::Error::ExclusiveAccess))
        }
        other => other,
    };
    result.map_err(failure)
}

fn failure(error: mtp_rs::Error) -> Error {
    use mtp_rs::Error as Mtp;
    match error {
        Mtp::ExclusiveAccess | Mtp::Busy => Error::DeviceBusy,
        Mtp::PermissionDenied => Error::DeviceDenied,
        Mtp::StorageFull => Error::DeviceFull,
        Mtp::Disconnected | Mtp::NoDevice | Mtp::DeviceReset => Error::DeviceDisconnected,
        other => Error::DeviceFailed {
            detail: other.to_string(),
        },
    }
}

/// O gerenciador de arquivos do GNOME e parentes monta o Kindle pelo gvfs, e
/// enquanto isso ninguém mais fala com ele. Desmontar é o mesmo que "ejetar" lá,
/// e o gvfs se recusa se estiver copiando algo.
#[cfg(target_os = "linux")]
mod gvfs {
    use std::process::Command;

    fn gio() -> Command {
        let mut gio = Command::new("gio");
        // As bibliotecas do AppImage não servem ao programa do sistema.
        gio.env_remove("LD_LIBRARY_PATH")
            .env_remove("GIO_MODULE_DIR")
            .env("LC_ALL", "C");
        gio
    }

    /// Se algum Kindle montado foi solto.
    pub fn release() -> bool {
        let Ok(list) = gio().args(["mount", "--list"]).output() else {
            return false;
        };
        String::from_utf8_lossy(&list.stdout)
            .lines()
            .filter_map(|line| line.split_once(" -> ").map(|(_, uri)| uri.trim()))
            .filter(|uri| uri.starts_with("mtp://") && uri.contains("Amazon"))
            .fold(false, |released, uri| {
                let unmounted = gio().args(["mount", "--unmount", uri]).status();
                unmounted.is_ok_and(|status| status.success()) || released
            })
    }
}

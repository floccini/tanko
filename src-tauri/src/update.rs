//! Atualização automática: procura ao abrir, baixa em segundo plano e instala ao fechar.
//!
//! Qualquer falha (sem internet, sem release, assinatura que não confere) fica só no
//! registro: o app segue como está e tenta de novo na próxima vez que abrir.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Default)]
pub struct Updates {
    checked: AtomicBool,
    /// A versão baixada e já conferida, à espera do fechamento.
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    /// Conversões em andamento: com alguma, nada é instalado.
    converting: AtomicUsize,
}

impl Updates {
    /// Marca uma conversão em andamento enquanto o valor devolvido existir.
    pub fn converting(&self) -> Converting<'_> {
        self.converting.fetch_add(1, Ordering::SeqCst);
        Converting(&self.converting)
    }
}

pub struct Converting<'a>(&'a AtomicUsize);

impl Drop for Converting<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// O que a tela precisa saber para o aviso.
#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Notice {
    Downloading { version: String },
    Ready { version: String },
    Failed,
}

#[tauri::command]
pub async fn check_update(
    app: AppHandle,
    updates: State<'_, Updates>,
    on_notice: Channel<Notice>,
) -> Result<(), ()> {
    if updates.checked.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    // Só falha se a janela já fechou, e aí não há a quem avisar.
    let tell = |notice| drop(on_notice.send(notice));
    if let Err(error) = download(&app, &updates, &tell).await {
        eprintln!("atualização: {error}");
        tell(Notice::Failed);
    }
    Ok(())
}

async fn download(
    app: &AppHandle,
    updates: &Updates,
    tell: &impl Fn(Notice),
) -> tauri_plugin_updater::Result<()> {
    // No Linux, só o AppImage se troca sozinho: o .deb e o .rpm pediriam a senha
    // de administrador ao fechar.
    #[cfg(target_os = "linux")]
    if app.env().appimage.is_none() {
        return Ok(());
    }
    // Quem fecha o app não quer vê-lo reabrir depois de instalar.
    let updater = app.updater_builder().restart_after_install(false).build()?;
    let Some(update) = updater.check().await? else {
        return Ok(());
    };
    let version = update.version.clone();
    tell(Notice::Downloading {
        version: version.clone(),
    });
    // O download só é aceito se a assinatura conferir com a chave pública do app.
    let bytes = update.download(|_, _| {}, || {}).await?;
    *updates.ready.lock().unwrap() = Some((update, bytes));
    tell(Notice::Ready { version });
    Ok(())
}

/// Chamado quando o app está saindo. No Windows, o instalador assume e o processo termina aqui.
pub fn install_on_exit(app: &AppHandle) {
    let updates = app.state::<Updates>();
    if updates.converting.load(Ordering::SeqCst) > 0 {
        return;
    }
    let Some((update, bytes)) = updates.ready.lock().unwrap().take() else {
        return;
    };
    if let Err(error) = update.install(bytes) {
        eprintln!("atualização: {error}");
    }
}

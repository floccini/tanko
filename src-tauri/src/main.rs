//! Casca do Tauri: só repassa comandos ao núcleo e eventos à tela.

// Sem janela de console no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod notify;
mod update;

use std::{path::PathBuf, sync::Arc};

#[cfg(not(target_os = "macos"))]
use tanko_core::Plugged;
use tanko_core::{Command, Core, Event, Folders, Internet, Mounted};
use tauri::{Manager, RunEvent, State, ipc::Channel};
use update::Updates;

const SEND_TO_KINDLE: &str = "https://www.amazon.com.br/sendtokindle";

#[tauri::command]
fn open_send_to_kindle() -> Result<(), String> {
    tauri_plugin_opener::open_url(SEND_TO_KINDLE, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn execute(
    core: State<'_, Arc<Core>>,
    updates: State<'_, Updates>,
    command: Command,
    on_event: Channel<Event>,
) -> Result<usize, String> {
    let core = Arc::clone(&core);
    let converts = matches!(
        command,
        Command::ConvertQueue { .. }
            | Command::ConvertSelected { .. }
            | Command::ConvertAnyway { .. }
    );
    if converts {
        notify::ask_permission();
    }
    // Os envios também adiam a atualização.
    let sends = matches!(
        command,
        Command::SendByCable { .. } | Command::SendToCalibre { .. }
    );
    let _converting = (converts || sends).then(|| updates.converting());
    // Fora da thread da interface, para a janela continuar respondendo.
    tauri::async_runtime::spawn_blocking(move || {
        // Quantos eventos foram: os grandes chegam à tela depois desta
        // resposta, e a tela espera por eles.
        let mut sent = 0;
        core.execute(command, |event| {
            // Só falha se a janela já fechou, e aí não há a quem avisar.
            sent += usize::from(on_event.send(event).is_ok());
        });
        sent
    })
    .await
    .map_err(|e| e.to_string())
}

/// Mostra o arquivo do Livro, selecionado, na pasta dele.
#[tauri::command]
fn show_book(book: PathBuf) -> Result<(), String> {
    tauri_plugin_opener::reveal_item_in_dir(book).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        // Tem de ser o primeiro plugin. Duas janelas gravariam a mesma Fila.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Updates::default())
        .setup(|app| {
            let paths = app.path();
            // Sem a pasta Documentos registrada no sistema, o app abre assim mesmo.
            let documents = paths
                .document_dir()
                .or_else(|_| paths.home_dir().map(|home| home.join("Documents")))?;
            let core = Core::new(Folders {
                books: documents.join("Tankō"),
                work: paths.app_cache_dir()?.join("trabalho"),
                data: paths.app_data_dir()?,
            });
            let core = core.with_web(Internet).with_usb(Mounted);
            // No macOS o sistema prende o Kindle MTP, e o envio fica de fora.
            #[cfg(not(target_os = "macos"))]
            let core = core.with_mtp(Plugged);
            app.manage(Arc::new(core));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            execute,
            show_book,
            open_send_to_kindle,
            notify::notify,
            update::check_update
        ])
        .build(tauri::generate_context!())
        .expect("não foi possível abrir o Tankō")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                update::install_on_exit(app);
            }
        });
}

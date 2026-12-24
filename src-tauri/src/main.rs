//! Casca do Tauri: só repassa comandos ao núcleo e eventos à tela.

// Sem janela de console no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use tanko_core::{Command, Core, Event, Folders};
use tauri::{AppHandle, Manager, ipc::Channel};

#[tauri::command]
async fn convert(app: AppHandle, source: PathBuf, on_event: Channel<Event>) -> Result<(), String> {
    let paths = app.path();
    let folders = Folders {
        books: paths
            .document_dir()
            .map_err(|e| e.to_string())?
            .join("Tankō"),
        work: paths
            .app_cache_dir()
            .map_err(|e| e.to_string())?
            .join("trabalho"),
    };
    // Fora da thread da interface, para a janela continuar respondendo.
    tauri::async_runtime::spawn_blocking(move || {
        Core::new(folders).execute(Command::Convert { source }, |event| {
            // Só falha se a janela já fechou, e aí não há a quem avisar.
            let _ = on_event.send(event);
        });
    })
    .await
    .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![convert])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir o Tankō");
}

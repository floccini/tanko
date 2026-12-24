//! Casca do Tauri: só repassa comandos ao núcleo e eventos à tela.

// Sem janela de console no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use tanko_core::{Command, Core, Event, Folders, Format, Settings};
use tauri::{AppHandle, Manager, ipc::Channel};

const SEND_TO_KINDLE: &str = "https://www.amazon.com.br/sendtokindle";

fn folders(app: &AppHandle) -> Result<Folders, String> {
    let paths = app.path();
    Ok(Folders {
        books: paths
            .document_dir()
            .map_err(|e| e.to_string())?
            .join("Tankō"),
        work: paths
            .app_cache_dir()
            .map_err(|e| e.to_string())?
            .join("trabalho"),
        data: paths.app_data_dir().map_err(|e| e.to_string())?,
    })
}

/// Para os comandos de configurações, que respondem com um único evento.
fn settings_after(app: &AppHandle, command: Command) -> Result<Settings, String> {
    let mut result = Err("o núcleo não respondeu".to_string());
    Core::new(folders(app)?).execute(command, |event| match event {
        Event::Settings { settings } => result = Ok(settings),
        other => result = Err(format!("{other:?}")),
    });
    result
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Result<Settings, String> {
    settings_after(&app, Command::LoadSettings)
}

#[tauri::command]
fn set_format(app: AppHandle, format: Format) -> Result<Settings, String> {
    settings_after(&app, Command::SetFormat { format })
}

#[tauri::command]
fn open_send_to_kindle() -> Result<(), String> {
    tauri_plugin_opener::open_url(SEND_TO_KINDLE, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn convert(
    app: AppHandle,
    source: PathBuf,
    format: Format,
    on_event: Channel<Event>,
) -> Result<(), String> {
    let folders = folders(&app)?;
    // Fora da thread da interface, para a janela continuar respondendo.
    tauri::async_runtime::spawn_blocking(move || {
        Core::new(folders).execute(Command::Convert { source, format }, |event| {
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
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            convert,
            load_settings,
            set_format,
            open_send_to_kindle
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir o Tankō");
}

//! Aviso do sistema ao fim de uma conversão. Uma falha aqui (permissão negada, sem
//! servidor de notificações) fica só no registro: o resultado continua na janela.

use notify_rust::Notification;
use tauri::AppHandle;

/// No macOS, pede a permissão de notificar: o sistema só pergunta na primeira vez.
/// Chamado ao começar a converter, com o usuário ainda diante da janela.
pub fn ask_permission() {
    #[cfg(target_os = "macos")]
    tauri::async_runtime::spawn_blocking(|| {
        if let Err(error) = notify_rust::request_auth_blocking() {
            eprintln!("notificação sem permissão: {error}");
        }
    });
}

#[tauri::command]
pub async fn notify(app: AppHandle, title: String, body: String) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let mut notification = Notification::new();
        notification.summary(&title).body(&body);
        // O Windows mostra o nome e o ícone do atalho que o instalador criou.
        #[cfg(windows)]
        notification.app_id(&app.config().identifier);
        #[cfg(target_os = "linux")]
        notification.appname("Tankō").icon("tanko");
        #[cfg(not(windows))]
        let _ = &app;
        if let Err(error) = notification.show() {
            eprintln!("notificação não mostrada: {error}");
        }
    })
    .await;
}

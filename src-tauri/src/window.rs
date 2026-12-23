//! Fechar a janela derruba as sessões: com alguma aberta, pergunta antes.

use std::time::Duration;

use tauri::{Manager as _, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt as _, MessageDialogButtons, MessageDialogKind};
use ynetconsole_core::{pick, tr};

use crate::state::AppState;

pub fn confirm_close(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let open = window.state::<AppState>().open_sessions();
    if open == 0 {
        return;
    }
    api.prevent_close();
    let message = if open == 1 {
        pick(
            "Há 1 sessão aberta. Fechar o Ynetconsole vai encerrá-la.",
            "1 session is open. Closing Ynetconsole will end it.",
        )
        .to_owned()
    } else {
        tr!(
            "Há {open} sessões abertas. Fechar o Ynetconsole vai encerrá-las.",
            "{open} sessions are open. Closing Ynetconsole will end them."
        )
    };
    let app = window.app_handle().clone();
    window
        .dialog()
        .message(message)
        .title("Ynetconsole")
        .kind(MessageDialogKind::Warning)
        .parent(window)
        .buttons(MessageDialogButtons::OkCancelCustom(
            pick("Fechar", "Close").into(),
            pick("Voltar", "Go back").into(),
        ))
        .show(move |confirmed| {
            if confirmed {
                app.state::<AppState>().close_sessions();
                // Tempo para o histórico registrar o fim de cada uma.
                std::thread::sleep(Duration::from_millis(300));
                app.exit(0);
            }
        });
}

//! Comandos Tauri chamados pela UI (`ui/api.js`). Cada um só delega ao
//! [`Backend`] guardado no estado do app.

use std::sync::Arc;

use tauri::ipc::Channel;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::backend::{
    Backend, ChatEvent, ChatRequest, EventSink, MemoryGrantAnswer, ModeState, ModelInfo,
    PermissionAnswer, Settings,
};

/// Backend compartilhado, registrado com `Builder::manage`.
pub type SharedBackend = Arc<dyn Backend>;

/// Lê as configurações.
#[tauri::command]
pub async fn settings_get(backend: State<'_, SharedBackend>) -> Result<Settings, String> {
    backend.settings_get().await
}

/// Grava as configurações.
#[tauri::command]
pub async fn settings_save(
    backend: State<'_, SharedBackend>,
    settings: Settings,
) -> Result<Settings, String> {
    backend.settings_save(settings).await
}

/// Lista os modelos disponíveis.
#[tauri::command]
pub async fn models_list(backend: State<'_, SharedBackend>) -> Result<Vec<ModelInfo>, String> {
    backend.models_list().await
}

/// Envia uma mensagem; os eventos da rodada chegam por `on_event`.
#[tauri::command]
pub async fn chat_send(
    backend: State<'_, SharedBackend>,
    req: ChatRequest,
    on_event: Channel<ChatEvent>,
) -> Result<(), String> {
    let sink: EventSink = Arc::new(move |event| on_event.send(event).map_err(|e| e.to_string()));
    backend.chat_send(req, sink).await
}

/// Interrompe uma rodada em andamento.
#[tauri::command]
pub async fn chat_cancel(backend: State<'_, SharedBackend>, run_id: String) -> Result<(), String> {
    backend.chat_cancel(run_id).await
}

/// Estado do árbitro de modos.
#[tauri::command]
pub async fn mode_state(backend: State<'_, SharedBackend>) -> Result<ModeState, String> {
    backend.mode_state().await
}

/// Resposta do usuário a um pedido de permissão do agente.
#[tauri::command]
pub async fn permission_answer(
    backend: State<'_, SharedBackend>,
    answer: PermissionAnswer,
) -> Result<(), String> {
    backend.permission_answer(answer).await
}

/// Resposta do usuário a um pedido de acesso à memória.
#[tauri::command]
pub async fn memory_grant_answer(
    backend: State<'_, SharedBackend>,
    answer: MemoryGrantAnswer,
) -> Result<(), String> {
    backend.memory_grant_answer(answer).await
}

/// Avisos de inicialização, entregues uma vez.
#[tauri::command]
pub async fn notices_take(backend: State<'_, SharedBackend>) -> Result<Vec<String>, String> {
    backend.notices_take().await
}

/// Abre o diálogo nativo de pasta e devolve o caminho escolhido, ou `None` se o usuário cancelou.
///
/// É o único jeito de a interface abrir um diálogo: o plugin `dialog` fica registrado só aqui,
/// sem nenhuma permissão `dialog:*` no capability. A pasta não é gravada neste comando; a
/// interface a coloca no campo e salva pelo caminho normal de `settings_save`.
#[tauri::command]
pub async fn workdir_pick(app: AppHandle, window: WebviewWindow) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Pasta de trabalho do agente")
        .set_parent(&window)
        .pick_folder(move |picked| {
            let _ = tx.send(picked);
        });
    let picked = rx
        .await
        .map_err(|_| "O seletor de pasta foi fechado sem resposta.".to_owned())?;
    folder_to_string(picked)
}

/// Converte a escolha do diálogo no texto que a interface mostra no campo.
fn folder_to_string(picked: Option<FilePath>) -> Result<Option<String>, String> {
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_| "Não foi possível usar a pasta escolhida.".to_owned())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn cancelled_dialog_gives_no_folder() {
        assert_eq!(folder_to_string(None), Ok(None));
    }

    #[test]
    fn chosen_folder_becomes_text() {
        let dir = PathBuf::from(r"C:\Projetos\teste");
        assert_eq!(
            folder_to_string(Some(FilePath::Path(dir.clone()))),
            Ok(Some(dir.to_string_lossy().into_owned()))
        );
    }

    #[test]
    fn choice_that_is_not_a_path_is_refused() {
        let url = "https://exemplo.com/pasta".parse().unwrap();
        let err = folder_to_string(Some(FilePath::Url(url))).unwrap_err();
        assert!(err.contains("pasta escolhida"), "{err}");
    }
}

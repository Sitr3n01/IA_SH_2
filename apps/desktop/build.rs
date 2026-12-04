//! Registra os comandos do app no manifesto de permissões do Tauri: cada um
//! ganha uma permissão `allow-<comando>`, listada em `capabilities/main.json`.

const COMMANDS: &[&str] = &[
    "settings_get",
    "settings_save",
    "models_list",
    "chat_send",
    "chat_cancel",
    "mode_state",
    "permission_answer",
    "memory_grant_answer",
    "memory_list",
    "memory_save",
    "memory_delete",
    "project_list",
    "project_save",
    "project_delete",
    "profile_get",
    "profile_set",
    "profile_delete",
    "audit_recent",
    "conversation_list",
    "conversation_move",
    "project_workdir_get",
    "project_workdir_set",
    "conversation_get",
    "conversation_rename",
    "conversation_delete",
    "notices_take",
    "workdir_pick",
    "diagnostics_run",
    "startup_get",
    "startup_set",
    "model_prefs_get",
    "model_prefs_save",
    "model_prefs_reset",
    "server_snapshot",
    "server_detail",
    "server_action",
    "server_claude",
    "tray_open",
    "tray_hide",
    "window_theme",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("falha ao gerar o contexto do Tauri");
}

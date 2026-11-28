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
    "notices_take",
    "workdir_pick",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("falha ao gerar o contexto do Tauri");
}

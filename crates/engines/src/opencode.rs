//! Lançador do OpenCode como motor ACP (`opencode acp`), isolado da configuração do usuário.
//!
//! O isolamento usa uma "casa" temporária (XDG_CONFIG_HOME, XDG_DATA_HOME e XDG_STATE_HOME)
//! e a configuração inteira em `OPENCODE_CONFIG_CONTENT`. Também desliga a leitura de
//! `~/.claude` (CLAUDE.md e skills), skills externas, config de projeto, plugins,
//! atualização automática e downloads de modelos e LSP.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::acp::AcpCommand;
use crate::launch::{CLIENT_HEADER, CLIENT_LABEL};

pub const PROVIDER_ID: &str = "ia-sh-2";

/// Onde procurar o executável nativo: a variável `IA_SH_OPENCODE`, o PATH (`opencode.exe`) e
/// o pacote global do npm (`%APPDATA%\npm\node_modules\opencode-ai\bin\opencode.exe`).
pub fn locate_opencode() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("IA_SH_OPENCODE").map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    let exe = if cfg!(windows) {
        "opencode.exe"
    } else {
        "opencode"
    };
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let candidate =
            PathBuf::from(appdata).join(r"npm\node_modules\opencode-ai\bin\opencode.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Modelo que o OpenCode vai usar, num provedor OpenAI-compatível.
#[derive(Clone, Debug)]
pub struct ProviderModel {
    pub base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub display_name: String,
    pub context_tokens: u64,
    pub output_tokens: u64,
    /// Esforço de raciocínio (`low`, `medium` ou `high`); `None` não manda nada.
    pub effort: Option<String>,
}

/// Configuração mínima do OpenCode: um único provedor e um único modelo, com edição e
/// shell pedindo permissão e acesso à web negado. Toda requisição leva `X-CIA-Client`.
pub fn config_for(model: &ProviderModel) -> Value {
    let mut config = json!({
        "$schema": "https://opencode.ai/config.json",
        "autoupdate": false,
        "share": "disabled",
        "enabled_providers": [PROVIDER_ID],
        "model": format!("{PROVIDER_ID}/{}", model.model_id),
        "small_model": format!("{PROVIDER_ID}/{}", model.model_id),
        "provider": {
            PROVIDER_ID: {
                "npm": "@ai-sdk/openai-compatible",
                "name": "IA_SH_2",
                "options": {
                    "baseURL": model.base_url,
                    "apiKey": model.api_key,
                    "headers": { CLIENT_HEADER: CLIENT_LABEL }
                },
                "models": {
                    model.model_id.clone(): {
                        "name": model.display_name,
                        "tool_call": true,
                        "reasoning": false,
                        "attachment": false,
                        "limit": { "context": model.context_tokens, "output": model.output_tokens }
                    }
                }
            }
        },
        "permission": { "edit": "ask", "bash": "ask", "webfetch": "deny" },
        "mcp": {}
    });
    if let Some(effort) = &model.effort {
        let entry = &mut config["provider"][PROVIDER_ID]["models"][&model.model_id];
        entry["options"] = json!({ "reasoningEffort": effort });
    }
    config
}

/// Monta o comando `opencode acp --cwd <cwd>` com o ambiente isolado em `home`.
pub fn acp_command(binary: &Path, home: &Path, cwd: &Path, config: &Value) -> AcpCommand {
    let mut env = BTreeMap::new();
    env.insert("OPENCODE_CONFIG_CONTENT".into(), config.to_string());
    for (var, sub) in [
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_STATE_HOME", "state"),
    ] {
        env.insert(var.into(), home.join(sub).to_string_lossy().into_owned());
    }
    for flag in [
        "OPENCODE_DISABLE_CLAUDE_CODE",
        "OPENCODE_DISABLE_EXTERNAL_SKILLS",
        "OPENCODE_DISABLE_PROJECT_CONFIG",
        "OPENCODE_DISABLE_AUTOUPDATE",
        "OPENCODE_DISABLE_MODELS_FETCH",
        "OPENCODE_DISABLE_LSP_DOWNLOAD",
        "OPENCODE_DISABLE_SHARE",
        "OPENCODE_DISABLE_DEFAULT_PLUGINS",
        "OPENCODE_PURE",
    ] {
        env.insert(flag.into(), "1".into());
    }
    AcpCommand {
        program: binary.to_path_buf(),
        args: vec![
            "acp".into(),
            "--cwd".into(),
            cwd.to_string_lossy().into_owned(),
        ],
        env,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> ProviderModel {
        ProviderModel {
            base_url: "http://127.0.0.1:1/v1".into(),
            api_key: "k".into(),
            model_id: "m".into(),
            display_name: "M".into(),
            context_tokens: 1000,
            output_tokens: 100,
            effort: None,
        }
    }

    #[test]
    fn config_tem_um_provedor_e_permissoes_restritas() {
        let c = config_for(&model());
        assert_eq!(c["model"], "ia-sh-2/m");
        assert_eq!(c["enabled_providers"], json!(["ia-sh-2"]));
        assert_eq!(
            c["provider"]["ia-sh-2"]["options"]["baseURL"],
            "http://127.0.0.1:1/v1"
        );
        assert_eq!(c["permission"]["edit"], "ask");
        assert_eq!(c["permission"]["bash"], "ask");
        assert_eq!(c["permission"]["webfetch"], "deny");
    }

    #[test]
    fn config_sem_esforco_nao_tem_opcoes_de_raciocinio() {
        let c = config_for(&model());
        let entry = &c["provider"]["ia-sh-2"]["models"]["m"];
        assert!(entry.get("options").is_none());
        assert_eq!(entry["reasoning"], false);
    }

    #[test]
    fn config_com_esforco_poe_reasoning_effort_nas_opcoes_do_modelo() {
        let c = config_for(&ProviderModel {
            effort: Some("high".into()),
            ..model()
        });
        let entry = &c["provider"]["ia-sh-2"]["models"]["m"];
        assert_eq!(entry["options"], json!({ "reasoningEffort": "high" }));
        // `reasoning: true` faria o OpenCode gerar variantes e escolher "low" por padrão.
        assert_eq!(entry["reasoning"], false);
    }

    #[test]
    fn config_rotula_o_cliente() {
        let c = config_for(&model());
        assert_eq!(
            c["provider"]["ia-sh-2"]["options"]["headers"],
            json!({ "X-CIA-Client": "ia-sh-2" })
        );
    }

    #[test]
    fn comando_isola_config_e_desliga_claude() {
        let cmd = acp_command(
            Path::new("oc.exe"),
            Path::new("H"),
            Path::new("W"),
            &json!({"a": 1}),
        );
        assert_eq!(cmd.args, vec!["acp", "--cwd", "W"]);
        assert_eq!(cmd.env["OPENCODE_CONFIG_CONTENT"], "{\"a\":1}");
        assert!(cmd.env["XDG_CONFIG_HOME"].starts_with('H'));
        assert_eq!(cmd.env["OPENCODE_DISABLE_CLAUDE_CODE"], "1");
        assert_eq!(cmd.env["OPENCODE_PURE"], "1");
    }
}

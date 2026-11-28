//! Lançamento isolado dos quatro motores, apontados para um endpoint de modelo.
//!
//! Cada motor recebe uma "casa" própria dentro de `home`, de modo que nenhum lê a
//! configuração, as credenciais, as skills ou os hooks do usuário:
//! - OpenCode: `XDG_*` + `OPENCODE_CONFIG_CONTENT` (ver [`crate::opencode`]);
//! - Claude Agent: `CLAUDE_CONFIG_DIR` + `ANTHROPIC_BASE_URL` / `ANTHROPIC_API_KEY`;
//! - Codex: `CODEX_HOME` com um `config.toml` de provedor próprio (Responses API);
//! - Hermes: `HERMES_HOME` com um `config.yaml` de provedor `custom`.

use std::path::Path;

use anyhow::Context;

use crate::acp::AcpCommand;
use crate::catalog::{EngineKind, launch_command};
use crate::opencode::{self, ProviderModel};

/// Para onde o motor manda as chamadas de modelo.
#[derive(Clone, Debug)]
pub struct ModelEndpoint {
    /// URL OpenAI-compatível terminada em `/v1` (OpenCode, Codex, Hermes).
    pub openai_base_url: String,
    /// URL raiz para o formato Anthropic (o SDK acrescenta `/v1/messages`).
    pub anthropic_base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub context_tokens: u64,
    pub output_tokens: u64,
}

/// `settings.json` do Claude isolado: modo de permissão Manual ("sempre perguntar").
pub const CLAUDE_SETTINGS: &str = r#"{ "permissions": { "defaultMode": "default" } }"#;

/// Nome da variável que leva a chave do modelo para o Codex.
pub const CODEX_KEY_ENV: &str = "IA_SH_MODEL_KEY";
pub const CODEX_PROVIDER_ID: &str = "ia-sh-2";

pub fn codex_config_toml(endpoint: &ModelEndpoint, cwd: &Path) -> String {
    let cwd = cwd.to_string_lossy();
    format!(
        r#"model = "{model}"
model_provider = "{provider}"
approval_policy = "on-request"
sandbox_mode = "read-only"
approvals_reviewer = "user"
model_context_window = {context}
model_max_output_tokens = {output}

[model_providers.{provider}]
name = "IA_SH_2"
base_url = "{base}"
env_key = "{key_env}"
wire_api = "responses"

[projects.'{cwd}']
trust_level = "trusted"
"#,
        model = endpoint.model_id,
        provider = CODEX_PROVIDER_ID,
        context = endpoint.context_tokens,
        output = endpoint.output_tokens,
        base = endpoint.openai_base_url,
        key_env = CODEX_KEY_ENV,
    )
}

pub fn hermes_config_yaml(endpoint: &ModelEndpoint) -> String {
    format!(
        "model:\n  default: \"{model}\"\n  provider: \"custom\"\n  base_url: \"{base}\"\n  api_key: \"{key}\"\n",
        model = endpoint.model_id,
        base = endpoint.openai_base_url,
        key = endpoint.api_key,
    )
}

/// Monta o comando ACP do motor, já isolado em `home` e apontado para `endpoint`.
pub fn isolated_command(
    kind: EngineKind,
    tools_dir: &Path,
    home: &Path,
    cwd: &Path,
    endpoint: &ModelEndpoint,
) -> anyhow::Result<AcpCommand> {
    if !kind.enabled() {
        anyhow::bail!(
            "motor {} desativado: {}; para reativar, defina {}=1",
            kind.id(),
            kind.disabled_reason().unwrap_or("sem motivo registrado"),
            kind.enable_var()
        );
    }
    let mut command = launch_command(kind, tools_dir)
        .with_context(|| format!("motor {} não instalado", kind.id()))?;
    match kind {
        EngineKind::OpenCode => {
            let model = ProviderModel {
                base_url: endpoint.openai_base_url.clone(),
                api_key: endpoint.api_key.clone(),
                model_id: endpoint.model_id.clone(),
                display_name: endpoint.model_id.clone(),
                context_tokens: endpoint.context_tokens,
                output_tokens: endpoint.output_tokens,
            };
            let home = home.join("opencode");
            std::fs::create_dir_all(&home)?;
            command =
                opencode::acp_command(&command.program, &home, cwd, &opencode::config_for(&model));
        }
        EngineKind::Claude => {
            let dir = home.join("claude");
            std::fs::create_dir_all(&dir)?;
            // Sem `defaultMode`, o adaptador abre a sessão em `auto` (o próprio Claude decide as
            // permissões) e escreve arquivos sem perguntar. O app exige o modo Manual.
            std::fs::write(dir.join("settings.json"), CLAUDE_SETTINGS)?;
            command.session_mode = Some("default".into());
            let env = &mut command.env;
            env.insert(
                "CLAUDE_CONFIG_DIR".into(),
                dir.to_string_lossy().into_owned(),
            );
            env.insert(
                "ANTHROPIC_BASE_URL".into(),
                endpoint.anthropic_base_url.clone(),
            );
            env.insert("ANTHROPIC_API_KEY".into(), endpoint.api_key.clone());
            for var in [
                "ANTHROPIC_MODEL",
                "ANTHROPIC_DEFAULT_OPUS_MODEL",
                "ANTHROPIC_DEFAULT_SONNET_MODEL",
                "ANTHROPIC_DEFAULT_HAIKU_MODEL",
                "ANTHROPIC_SMALL_FAST_MODEL",
            ] {
                env.insert(var.into(), endpoint.model_id.clone());
            }
            for flag in [
                "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
                "DISABLE_AUTOUPDATER",
                "DISABLE_TELEMETRY",
                "DISABLE_ERROR_REPORTING",
            ] {
                env.insert(flag.into(), "1".into());
            }
        }
        EngineKind::Codex => {
            let dir = home.join("codex");
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join("config.toml"), codex_config_toml(endpoint, cwd))?;
            // O adaptador abre em "agent" (Auto review: o próprio Codex aprova). "read-only"
            // manda toda escrita e todo acesso à rede para a aprovação do usuário.
            command.session_mode = Some("read-only".into());
            let env = &mut command.env;
            env.insert("CODEX_HOME".into(), dir.to_string_lossy().into_owned());
            env.insert(CODEX_KEY_ENV.into(), endpoint.api_key.clone());
            env.insert("MODEL_PROVIDER".into(), CODEX_PROVIDER_ID.into());
            env.insert("NO_BROWSER".into(), "1".into());
        }
        EngineKind::Hermes => {
            let dir = home.join("hermes");
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join("config.yaml"), hermes_config_yaml(endpoint))?;
            command
                .env
                .insert("HERMES_HOME".into(), dir.to_string_lossy().into_owned());
        }
    }
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint() -> ModelEndpoint {
        ModelEndpoint {
            openai_base_url: "http://127.0.0.1:9/v1".into(),
            anthropic_base_url: "http://127.0.0.1:9".into(),
            api_key: "k".into(),
            model_id: "m".into(),
            context_tokens: 1000,
            output_tokens: 100,
        }
    }

    #[test]
    fn codex_toml_aponta_para_o_endpoint() {
        let toml = codex_config_toml(&endpoint(), Path::new(r"C:\ws"));
        assert!(toml.contains("model_provider = \"ia-sh-2\""));
        assert!(toml.contains("base_url = \"http://127.0.0.1:9/v1\""));
        assert!(toml.contains("wire_api = \"responses\""));
        assert!(toml.contains(r"[projects.'C:\ws']"));
    }

    #[test]
    fn hermes_yaml_usa_provedor_custom() {
        let yaml = hermes_config_yaml(&endpoint());
        assert!(yaml.contains("provider: \"custom\""));
        assert!(yaml.contains("base_url: \"http://127.0.0.1:9/v1\""));
    }
}

//! Executor genérico de motores ACP (Agent Client Protocol, v1 estável).
//!
//! Sobe o agente como subprocesso, faz `initialize` → `session/new` → `session/prompt`,
//! repassa cada `session/update` como [`EngineEvent`] e responde pedidos de permissão
//! segundo uma [`PermissionPolicy`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    ContentBlock, InitializeRequest, NewSessionRequest, PermissionOptionKind, PromptRequest,
    RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse,
    SelectedPermissionOutcome, SessionNotification, SetSessionModeRequest, TextContent,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, LineDirection};
use serde_json::Value;

/// Como lançar um agente ACP.
#[derive(Clone, Debug, Default)]
pub struct AcpCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Variáveis acrescentadas ao ambiente herdado.
    pub env: BTreeMap<String, String>,
    /// Modo de sessão a aplicar logo depois do `session/new` (`session/set_mode`). Se o
    /// motor não oferecer esse modo, a rodada falha em vez de seguir num modo mais permissivo.
    pub session_mode: Option<String>,
}

/// Resposta automática aos pedidos de permissão. A interface definitiva troca isso por
/// uma pergunta ao usuário.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionPolicy {
    /// Escolhe a opção `allow_once` (nunca `allow_always`).
    AllowOnce,
    /// Escolhe a opção `reject_once`.
    Reject,
}

#[derive(Clone, Debug)]
pub struct EngineEvent {
    /// Milissegundos desde o início da rodada.
    pub at_ms: u128,
    /// Valor de `sessionUpdate` (ex.: `agent_message_chunk`, `tool_call`).
    pub kind: String,
    pub payload: Value,
}

impl EngineEvent {
    /// Texto do bloco de conteúdo, para `agent_message_chunk` e `agent_thought_chunk`.
    pub fn text(&self) -> Option<&str> {
        self.payload
            .pointer("/content/text")
            .and_then(Value::as_str)
    }
}

#[derive(Clone, Debug)]
pub struct PermissionRecord {
    pub at_ms: u128,
    pub title: String,
    pub options: Vec<String>,
    pub chosen: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct RunReport {
    pub agent_info: Option<Value>,
    pub session_id: String,
    pub stop_reason: String,
    pub events: Vec<EngineEvent>,
    pub permissions: Vec<PermissionRecord>,
    /// Últimas linhas de stderr do agente (no máximo [`STDERR_TAIL`]).
    pub stderr_tail: Vec<String>,
    pub elapsed_ms: u128,
    /// Modos de sessão anunciados no `session/new` (inclui o modo atual).
    pub session_modes: Option<Value>,
    /// Modo aplicado com `session/set_mode`, se algum.
    pub session_mode_applied: Option<String>,
}

impl RunReport {
    /// Todo o texto de resposta do agente, na ordem em que chegou.
    pub fn agent_text(&self) -> String {
        self.events
            .iter()
            .filter(|e| e.kind == "agent_message_chunk")
            .filter_map(EngineEvent::text)
            .collect()
    }

    pub fn count(&self, kind: &str) -> usize {
        self.events.iter().filter(|e| e.kind == kind).count()
    }
}

pub const STDERR_TAIL: usize = 200;

/// Com `IA_SH_ACP_TRACE=1`, todo o tráfego (stdin, stdout, stderr) vai para o stderr,
/// cortado neste número de caracteres por linha.
pub const TRACE_LINE_MAX: usize = 600;

fn trace_enabled() -> bool {
    std::env::var_os("IA_SH_ACP_TRACE").is_some_and(|v| v == "1")
}

pub type EventSink = Arc<dyn Fn(&EngineEvent) + Send + Sync>;

/// Escolhe a opção de permissão pelo `kind`, nunca pela posição ou pelo nome.
pub fn choose_option(
    request: &RequestPermissionRequest,
    policy: PermissionPolicy,
) -> Option<String> {
    let wanted = match policy {
        PermissionPolicy::AllowOnce => PermissionOptionKind::AllowOnce,
        PermissionPolicy::Reject => PermissionOptionKind::RejectOnce,
    };
    request
        .options
        .iter()
        .find(|o| o.kind == wanted)
        .map(|o| o.option_id.to_string())
}

/// Roda um único prompt numa sessão nova e devolve o relatório.
pub async fn run_single_prompt(
    command: &AcpCommand,
    cwd: &Path,
    prompt: &str,
    policy: PermissionPolicy,
    on_event: EventSink,
) -> anyhow::Result<RunReport> {
    let started = Instant::now();
    let report = Arc::new(Mutex::new(RunReport::default()));

    let stderr_report = report.clone();
    let trace = trace_enabled();
    let agent = AcpAgent::new(
        AcpAgentConfig::new(&command.program)
            .args(command.args.iter().cloned())
            .envs(command.env.iter().map(|(k, v)| (k.clone(), v.clone()))),
    )
    .with_debug(move |line, direction| {
        if trace {
            let shown: String = line.chars().take(TRACE_LINE_MAX).collect();
            eprintln!("[acp {direction:?}] {shown}");
        }
        if direction == LineDirection::Stderr {
            let mut r = stderr_report.lock().expect("report lock");
            r.stderr_tail.push(line.to_string());
            let excess = r.stderr_tail.len().saturating_sub(STDERR_TAIL);
            r.stderr_tail.drain(..excess);
        }
    });

    let notif_report = report.clone();
    let perm_report = report.clone();
    let main_report = report.clone();
    let cwd = cwd.to_path_buf();
    let prompt = prompt.to_string();
    let session_mode = command.session_mode.clone();

    let outcome = agent_client_protocol::Client
        .v1()
        .name("ia-sh-2")
        .on_receive_notification(
            async move |notification: SessionNotification, _cx| {
                let payload = serde_json::to_value(&notification.update).unwrap_or(Value::Null);
                let kind = payload
                    .get("sessionUpdate")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string();
                let event = EngineEvent {
                    at_ms: started.elapsed().as_millis(),
                    kind,
                    payload,
                };
                on_event(&event);
                notif_report.lock().expect("report lock").events.push(event);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |request: RequestPermissionRequest, responder, _cx| {
                let chosen = choose_option(&request, policy);
                let record = PermissionRecord {
                    at_ms: started.elapsed().as_millis(),
                    title: request.tool_call.fields.title.clone().unwrap_or_default(),
                    options: request
                        .options
                        .iter()
                        .map(|o| format!("{:?}:{}", o.kind, o.name))
                        .collect(),
                    chosen: chosen.clone(),
                };
                perm_report
                    .lock()
                    .expect("report lock")
                    .permissions
                    .push(record);
                let outcome = match chosen {
                    Some(id) => {
                        RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(id))
                    }
                    None => RequestPermissionOutcome::Cancelled,
                };
                responder.respond(RequestPermissionResponse::new(outcome))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .connect_with(agent, async move |connection: ConnectionTo<Agent>| {
            let init = connection
                .send_request(InitializeRequest::new(ProtocolVersion::V1))
                .block_task()
                .await?;
            let session = connection
                .send_request(NewSessionRequest::new(cwd))
                .block_task()
                .await?;
            {
                let mut r = main_report.lock().expect("report lock");
                r.agent_info = serde_json::to_value(&init.agent_info).ok();
                r.session_id = session.session_id.to_string();
                r.session_modes = serde_json::to_value(&session.modes).ok();
            }
            if let Some(wanted) = &session_mode {
                let offered = session.modes.as_ref().is_some_and(|m| {
                    m.available_modes
                        .iter()
                        .any(|mode| mode.id.to_string() == *wanted)
                });
                if !offered {
                    return Err(agent_client_protocol::Error::internal_error().data(
                        Value::String(format!(
                            "o motor não oferece o modo de sessão {wanted:?}; modos: {:?}",
                            serde_json::to_value(&session.modes).unwrap_or(Value::Null)
                        )),
                    ));
                }
                connection
                    .send_request(SetSessionModeRequest::new(
                        session.session_id.clone(),
                        wanted.clone(),
                    ))
                    .block_task()
                    .await?;
                main_report
                    .lock()
                    .expect("report lock")
                    .session_mode_applied = Some(wanted.clone());
            }
            let response = connection
                .send_request(PromptRequest::new(
                    session.session_id.clone(),
                    vec![ContentBlock::Text(TextContent::new(prompt))],
                ))
                .block_task()
                .await?;
            Ok(format!("{:?}", response.stop_reason))
        })
        .await;

    let mut final_report = report.lock().expect("report lock").clone();
    final_report.elapsed_ms = started.elapsed().as_millis();
    match outcome {
        Ok(stop) => {
            final_report.stop_reason = stop;
            Ok(final_report)
        }
        Err(err) => Err(anyhow::anyhow!(
            "a rodada ACP falhou: {err}\n--- stderr do agente (fim) ---\n{}",
            final_report.stderr_tail.join("\n")
        )),
    }
}

/// Só faz o `initialize` e devolve a resposta (agente, capacidades, métodos de autenticação).
/// Não abre sessão nem chama modelo nenhum: serve para conferir que o motor sobe e fala ACP.
pub async fn probe_initialize(command: &AcpCommand) -> anyhow::Result<Value> {
    let stderr: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let stderr_sink = stderr.clone();
    let agent = AcpAgent::new(
        AcpAgentConfig::new(&command.program)
            .args(command.args.iter().cloned())
            .envs(command.env.iter().map(|(k, v)| (k.clone(), v.clone()))),
    )
    .with_debug(move |line, direction| {
        if direction == LineDirection::Stderr {
            let mut lines = stderr_sink.lock().expect("stderr lock");
            lines.push(line.to_string());
            let excess = lines.len().saturating_sub(STDERR_TAIL);
            lines.drain(..excess);
        }
    });
    let outcome = agent_client_protocol::Client
        .v1()
        .name("ia-sh-2")
        .connect_with(agent, async move |connection: ConnectionTo<Agent>| {
            let init = connection
                .send_request(InitializeRequest::new(ProtocolVersion::V1))
                .block_task()
                .await?;
            Ok(serde_json::to_value(&init).unwrap_or(Value::Null))
        })
        .await;
    outcome.map_err(|err| {
        anyhow::anyhow!(
            "initialize falhou: {err}\n--- stderr do agente (fim) ---\n{}",
            stderr.lock().expect("stderr lock").join("\n")
        )
    })
}

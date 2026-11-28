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
    InitializeRequest, PermissionOptionKind, RequestPermissionRequest,
};
use agent_client_protocol::{AcpAgent, AcpAgentConfig, Agent, LineDirection};
use serde_json::Value;

use crate::session::{
    AgentSession, MappedChoice, PermissionChoice, PermissionDecider, PermissionPrompt,
    SessionConfig, map_choice,
};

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

pub(crate) fn trace_enabled() -> bool {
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

/// Decisor que aplica uma [`PermissionPolicy`] fixa e registra cada pedido no relatório.
struct PolicyDecider {
    policy: PermissionPolicy,
    started: Instant,
    report: Arc<Mutex<RunReport>>,
}

#[async_trait::async_trait]
impl PermissionDecider for PolicyDecider {
    async fn decide(&self, prompt: PermissionPrompt) -> PermissionChoice {
        let choice = match self.policy {
            PermissionPolicy::AllowOnce => PermissionChoice::AllowOnce,
            PermissionPolicy::Reject => PermissionChoice::Reject,
        };
        let chosen = match map_choice(&prompt.options, choice) {
            MappedChoice::Option(id) => Some(id),
            MappedChoice::Cancel => None,
        };
        let record = PermissionRecord {
            at_ms: self.started.elapsed().as_millis(),
            title: prompt.title.clone(),
            options: prompt
                .options
                .iter()
                .map(|o| format!("{}:{}", pascal_case(&o.kind), o.name))
                .collect(),
            chosen,
        };
        self.report
            .lock()
            .expect("report lock")
            .permissions
            .push(record);
        choice
    }
}

/// `allow_once` → `AllowOnce` (o formato de depuração que o relatório sempre usou).
fn pascal_case(snake: &str) -> String {
    snake
        .split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

/// Roda um único prompt numa sessão nova e devolve o relatório.
///
/// É uma [`AgentSession`] de um turno só, com um decisor que aplica `policy`.
pub async fn run_single_prompt(
    command: &AcpCommand,
    cwd: &Path,
    prompt: &str,
    policy: PermissionPolicy,
    on_event: EventSink,
) -> anyhow::Result<RunReport> {
    let started = Instant::now();
    let report = Arc::new(Mutex::new(RunReport::default()));
    let event_report = report.clone();
    let sink: EventSink = Arc::new(move |event: &EngineEvent| {
        on_event(event);
        event_report
            .lock()
            .expect("report lock")
            .events
            .push(event.clone());
    });
    let session = AgentSession::start(SessionConfig {
        command: command.clone(),
        cwd: cwd.to_path_buf(),
        mcp_servers: Vec::new(),
        decider: Arc::new(PolicyDecider {
            policy,
            started,
            report: report.clone(),
        }),
        on_event: sink,
    })
    .await?;
    {
        let info = session.info();
        let mut r = report.lock().expect("report lock");
        r.agent_info = info.agent_info.clone();
        r.session_id = session.session_id().to_string();
        r.session_modes = info.session_modes.clone();
        r.session_mode_applied = info.session_mode_applied.clone();
    }
    let outcome = session.prompt(prompt).await;
    let stderr_tail = session.stderr_tail();
    let _ = session.close().await;

    let mut final_report = report.lock().expect("report lock").clone();
    final_report.elapsed_ms = started.elapsed().as_millis();
    final_report.stderr_tail = stderr_tail;
    match outcome {
        Ok(stop) => {
            final_report.stop_reason = stop;
            Ok(final_report)
        }
        Err(err) => Err(anyhow::anyhow!(
            "a rodada ACP falhou: {err}
--- stderr do agente (fim) ---
{}",
            final_report.stderr_tail.join(
                "
"
            )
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

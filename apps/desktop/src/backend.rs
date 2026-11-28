// Contrato público do backend: parte dos campos só será lida quando o backend real existir.
#![allow(dead_code)]

//! Contrato entre a interface e o backend real.
//!
//! Os tipos abaixo são o JSON que a UI (`ui/api.js`) troca com os comandos.
//! Há duas implementações: `DemoBackend` (dados de mentira, sem rede; `IA_SH_DEMO=1`) e
//! `real::RealBackend`, que liga `app-core` (configurações e árbitro), `edge-client`
//! (modelos e chat), `memory` (concessões) e `engines` (agente).

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Configurações do usuário (as mesmas da tela de configurações).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Apelido mostrado na barra lateral.
    pub nickname: String,
    /// Nome completo (opcional, pode ficar vazio).
    pub full_name: String,
    /// Tecla de envio das mensagens.
    pub send_shortcut: SendShortcut,
    /// Desativa animações.
    pub reduce_motion: bool,
    /// Id do modelo do chat (veja [`ModelInfo::id`]).
    pub model: String,
    /// Id do modelo do agente (vazio = nenhum escolhido).
    #[serde(default)]
    pub agent_model: String,
    /// Id do motor do agente: `opencode`, `claude` ou `codex`.
    pub engine: String,
    /// Esforço de raciocínio.
    pub effort: Effort,
    /// Pasta em que o agente trabalha (vazio = não definida; o modo agente exige uma).
    #[serde(default)]
    pub agent_workdir: String,
    /// O Claude importa as skills e os hooks do usuário para a pasta do app (padrão: ligado).
    #[serde(default = "default_true")]
    pub claude_load_user_config: bool,
}

fn default_true() -> bool {
    true
}

/// Tecla que envia a mensagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SendShortcut {
    /// Enter envia; Shift + Enter quebra a linha.
    Enter,
    /// Ctrl + Enter envia.
    CtrlEnter,
}

/// Esforço de raciocínio do modelo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Baixo.
    Low,
    /// Médio.
    Medium,
    /// Alto.
    High,
}

/// Um modelo disponível no servidor local.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    /// Identificador estável enviado ao servidor.
    pub id: String,
    /// Nome exibido.
    pub name: String,
    /// Frase curta exibida sob o nome.
    pub description: String,
    /// Se o modelo serve ao modo agente (atalho para `role` ser agente ou ambos).
    pub agent_capable: bool,
    /// Papel do modelo no catálogo `modelos.toml`: `chat`, `agent` ou `both`.
    pub role: String,
}

/// Modo de uso do servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunMode {
    /// Conversa simples.
    Chat,
    /// Agente via ACP.
    Agent,
}

/// Quem escreveu uma mensagem do histórico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HistoryRole {
    /// O usuário.
    User,
    /// O modelo.
    Assistant,
}

/// Uma mensagem anterior da conversa (a UI guarda e reenvia o histórico do chat).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryMessage {
    /// Quem escreveu.
    pub role: HistoryRole,
    /// Texto.
    pub content: String,
}

/// Pedido de uma mensagem (chat ou agente).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatRequest {
    /// Id único da rodada, gerado pela UI; serve para cancelar.
    pub run_id: String,
    /// Chat ou agente.
    pub mode: RunMode,
    /// Conversa à qual a mensagem pertence.
    pub conversation_id: String,
    /// Id do modelo.
    pub model: String,
    /// Id do motor do agente (só no modo agente).
    pub engine: Option<String>,
    /// Esforço de raciocínio.
    pub effort: Effort,
    /// Texto do usuário.
    pub text: String,
    /// Mensagens anteriores desta conversa (só o chat usa; o agente guarda a própria sessão).
    #[serde(default)]
    pub history: Vec<HistoryMessage>,
}

/// Evento de uma rodada, enviado à UI pelo `Channel`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ChatEvent {
    /// A rodada espera na fila do modo (posição a partir de 1).
    Queued {
        /// Posição na fila.
        position: u32,
    },
    /// A rodada começou.
    Started,
    /// Pedaço de texto da resposta.
    Delta {
        /// Texto a acrescentar.
        text: String,
    },
    /// Pedaço do raciocínio do modelo (mostrado à parte, recolhido).
    Reasoning {
        /// Texto a acrescentar.
        text: String,
    },
    /// Contagem de tokens da resposta.
    #[serde(rename_all = "camelCase")]
    Usage {
        /// Tokens do prompt.
        prompt_tokens: u32,
        /// Tokens gerados.
        completion_tokens: u32,
    },
    /// Uma ferramenta do agente começou, avançou ou terminou (junte pelo `id`).
    Tool(ToolEvent),
    /// Aviso que não interrompe a rodada.
    Notice {
        /// Mensagem para o usuário.
        message: String,
    },
    /// O agente pede permissão para agir; responda com `permission_answer`.
    PermissionRequest(PermissionRequest),
    /// Pedem trechos da memória pessoal; responda com `memory_grant_answer`.
    MemoryGrantRequest(MemoryGrantRequest),
    /// A rodada terminou.
    Done {
        /// Como terminou.
        reason: DoneReason,
    },
    /// A rodada falhou.
    Error {
        /// Mensagem para o usuário.
        message: String,
    },
}

/// Andamento de uma ferramenta do agente. Campos ausentes mantêm o valor anterior.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolEvent {
    /// Identificador da chamada.
    pub id: String,
    /// Título (por exemplo, o comando).
    pub title: Option<String>,
    /// Tipo (`read`, `edit`, `execute`, ...).
    pub kind: Option<String>,
    /// Situação atual.
    pub status: Option<ToolStatus>,
    /// Texto de detalhe (saída ou diferença), já limitado.
    pub detail: Option<String>,
}

/// Situação de uma ferramenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    /// Ainda não começou (aguarda permissão, por exemplo).
    Pending,
    /// Em execução.
    Running,
    /// Terminou bem.
    Complete,
    /// Falhou.
    Failed,
}

/// Motivo do fim de uma rodada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DoneReason {
    /// Terminou normalmente.
    Completed,
    /// Interrompida pelo usuário.
    Cancelled,
}

/// Pedido de permissão do agente (texto já pronto para exibir).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionRequest {
    /// Id do pedido, devolvido em [`PermissionAnswer`].
    pub id: String,
    /// Pergunta exibida.
    pub title: String,
    /// Comando ou ação proposta.
    pub command: String,
    /// Explicação curta do efeito.
    pub description: String,
    /// Quem pede: motor, modelo e projeto.
    pub who: String,
}

/// Decisão do usuário sobre uma permissão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionDecision {
    /// Permitir só desta vez.
    Once,
    /// Permitir esta ação até fechar a sessão.
    Session,
    /// Negar.
    Deny,
}

/// Resposta a um [`PermissionRequest`].
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionAnswer {
    /// Id do pedido.
    pub request_id: String,
    /// Decisão do usuário.
    pub decision: PermissionDecision,
}

/// Trecho da memória pessoal que pode ser liberado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryScope {
    /// Perfil e preferências.
    Profile,
    /// Projetos.
    Projects,
    /// Ideias e aprendizados.
    Memories,
}

/// Pedido de acesso à memória pessoal.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGrantRequest {
    /// Id do pedido, devolvido em [`MemoryGrantAnswer`].
    pub id: String,
    /// Trechos pedidos (a UI os deixa pré-selecionados).
    pub scopes: Vec<MemoryScope>,
    /// Por que o acesso foi pedido.
    pub reason: String,
}

/// Resposta a um pedido de memória (ou concessão espontânea).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGrantAnswer {
    /// Id do pedido; `None` quando o usuário libera sem ter sido perguntado
    /// (vale para a próxima conversa).
    pub request_id: Option<String>,
    /// Trechos liberados; vazio significa negado.
    pub scopes: Vec<MemoryScope>,
}

/// Quem segura o servidor agora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Holder {
    /// Ninguém.
    Free,
    /// O modo chat.
    Chat,
    /// O modo agente.
    Agent,
}

/// Estado do árbitro de modos: um modo em uso deixa o outro indisponível.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeState {
    /// Quem segura o servidor.
    pub holder: Holder,
    /// O modo chat pode começar agora.
    pub chat_available: bool,
    /// O modo agente pode começar agora.
    pub agent_available: bool,
    /// Motivo da indisponibilidade, em português.
    pub reason: Option<String>,
    /// Posição do pedido do usuário na fila, se houver.
    pub queue_position: Option<u32>,
    /// O servidor local respondeu à última verificação.
    pub server_online: bool,
}

/// Destino dos eventos de uma rodada. Devolve erro quando a UI já não escuta.
pub type EventSink = Arc<dyn Fn(ChatEvent) -> Result<(), String> + Send + Sync>;

/// Tudo o que a interface precisa do resto do programa.
///
/// Os erros viram texto exibido ao usuário, por isso são `String` em pt-BR.
#[async_trait]
pub trait Backend: Send + Sync + 'static {
    /// Lê as configurações.
    async fn settings_get(&self) -> Result<Settings, String>;
    /// Grava as configurações e devolve o valor gravado.
    async fn settings_save(&self, settings: Settings) -> Result<Settings, String>;
    /// Lista os modelos do servidor.
    async fn models_list(&self) -> Result<Vec<ModelInfo>, String>;
    /// Executa uma rodada, emitindo eventos em `sink`; retorna ao terminar.
    async fn chat_send(&self, req: ChatRequest, sink: EventSink) -> Result<(), String>;
    /// Interrompe a rodada `run_id` (sem erro se ela já terminou).
    async fn chat_cancel(&self, run_id: String) -> Result<(), String>;
    /// Estado atual do árbitro de modos.
    async fn mode_state(&self) -> Result<ModeState, String>;
    /// Registra a decisão do usuário sobre uma permissão do agente.
    async fn permission_answer(&self, answer: PermissionAnswer) -> Result<(), String>;
    /// Registra a decisão do usuário sobre o acesso à memória.
    async fn memory_grant_answer(&self, answer: MemoryGrantAnswer) -> Result<(), String>;
    /// Avisos de inicialização (por exemplo, configuração inválida). Cada aviso sai uma vez só.
    async fn notices_take(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// Encerra o que ficou aberto (sessões de agente) ao fechar o app.
    async fn shutdown(&self) {}
}

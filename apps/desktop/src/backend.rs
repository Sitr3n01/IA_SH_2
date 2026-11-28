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

/// Uma mensagem anterior da conversa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryMessage {
    /// Quem escreveu.
    pub role: HistoryRole,
    /// Texto.
    pub content: String,
}

/// Uma conversa guardada, sem as mensagens (a barra lateral lista estas). Os tempos são em
/// milissegundos Unix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    /// Identificador (gerado pela interface).
    pub id: String,
    /// Título (o começo da primeira mensagem, até o dono renomear).
    pub title: String,
    /// Chat ou agente: o modo em que a conversa começou e continua.
    pub mode: RunMode,
    /// Motor do agente (só no modo agente).
    pub engine: Option<String>,
    /// Id do modelo com que a conversa começou.
    pub model: Option<String>,
    /// Criação.
    pub created_at: i64,
    /// Última mensagem.
    pub updated_at: i64,
}

/// Uma mensagem guardada (só texto).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationMessage {
    /// Quem escreveu.
    pub role: HistoryRole,
    /// Texto.
    pub content: String,
    /// Momento da gravação (milissegundos Unix).
    pub created_at: i64,
}

/// Uma conversa guardada com as mensagens em ordem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConversationDetail {
    /// A conversa.
    pub conversation: ConversationSummary,
    /// As mensagens, da mais antiga para a mais nova.
    pub messages: Vec<ConversationMessage>,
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
    /// Obsoleto: o backend real monta o histórico pelo banco das conversas e ignora este campo.
    /// Fica só para a interface antiga não quebrar.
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

/// Uma memória como a tela a mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryNote {
    /// Identificador.
    pub id: i64,
    /// Projeto a que pertence, se houver.
    pub project_id: Option<i64>,
    /// Título.
    pub title: String,
    /// Texto.
    pub body: String,
    /// Etiquetas, separadas por espaço.
    pub tags: String,
    /// Criação (UTC, ISO 8601).
    pub created_at: String,
    /// Última alteração (UTC, ISO 8601).
    pub updated_at: String,
}

/// Memória a criar (sem `id`) ou a substituir (com `id`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryDraft {
    /// Memória a editar; `None` cria uma nova.
    #[serde(default)]
    pub id: Option<i64>,
    /// Projeto a que pertence, se houver.
    #[serde(default)]
    pub project_id: Option<i64>,
    /// Título (obrigatório).
    pub title: String,
    /// Texto.
    #[serde(default)]
    pub body: String,
    /// Etiquetas, separadas por espaço.
    #[serde(default)]
    pub tags: String,
}

/// Um projeto como a tela o mostra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectNote {
    /// Identificador.
    pub id: i64,
    /// Nome.
    pub name: String,
    /// Resumo.
    pub summary: String,
    /// Última alteração (UTC, ISO 8601).
    pub updated_at: String,
}

/// Projeto a criar (sem `id`) ou a substituir (com `id`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDraft {
    /// Projeto a editar; `None` cria um novo.
    #[serde(default)]
    pub id: Option<i64>,
    /// Nome (obrigatório).
    pub name: String,
    /// Resumo.
    #[serde(default)]
    pub summary: String,
}

/// Um fato do perfil (chave e valor).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileFact {
    /// Chave (por exemplo `nome`).
    pub key: String,
    /// Valor.
    pub value: String,
}

/// Uma linha da auditoria das leituras da memória. A tela só lê; nada aqui se grava de volta.
///
/// Não leva o id da sessão do motor nem o token da ponte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditItem {
    /// Identificador da linha.
    pub id: i64,
    /// Momento (UTC, ISO 8601).
    pub at: String,
    /// Quem pediu (motor e modelo).
    pub subject: String,
    /// Trecho pedido: `profile`, `projects` ou `memories` (pedidos inválidos também aparecem).
    pub scope: String,
    /// Ferramenta pedida.
    pub action: String,
    /// Consulta feita pelo agente.
    pub query: String,
    /// O que foi entregue: ids de memórias e projetos ou chaves do perfil.
    pub result_ids: Vec<String>,
    /// Decisão (`allow_once`, `allow_session`, `deny`, `deny_timeout`...).
    pub decision: String,
}

/// Limites da memória pessoal. Valem para o app inteiro: o que passa daqui o banco cortaria ao
/// ser lido pela ponte, e o que o app grava nunca deve ser lido pela metade.
pub mod limits {
    /// Caracteres do título de uma memória.
    pub const TITLE: usize = 200;
    /// Caracteres do texto de uma memória (o mesmo corte da leitura pela ponte).
    pub const BODY: usize = memory::MAX_BODY_CHARS;
    /// Caracteres das etiquetas.
    pub const TAGS: usize = 200;
    /// Caracteres do nome de um projeto.
    pub const PROJECT_NAME: usize = 120;
    /// Caracteres do resumo de um projeto (a leitura corta em 1000).
    pub const PROJECT_SUMMARY: usize = 1000;
    /// Caracteres da chave do perfil.
    pub const PROFILE_KEY: usize = 64;
    /// Caracteres do valor do perfil (a leitura corta em 2000).
    pub const PROFILE_VALUE: usize = 2000;
    /// Quantos fatos o perfil guarda (a leitura devolve até 200).
    pub const PROFILE_ENTRIES: usize = 200;
    /// Quantos projetos existem (a leitura devolve até 100).
    pub const PROJECTS: usize = 100;
    /// Quantas memórias existem.
    pub const MEMORIES: usize = 1000;
    /// Linhas da auditoria numa consulta, no máximo.
    pub const AUDIT_MAX: usize = 200;
    /// Linhas da auditoria quando a tela não diz quantas quer.
    pub const AUDIT_DEFAULT: usize = 50;
    /// Caracteres do título de uma conversa renomeada.
    pub const CONVERSATION_TITLE: usize = 100;
    /// Caracteres do título que nasce do começo da primeira mensagem.
    pub const TITLE_FROM_TEXT: usize = 60;
    /// Conversas numa listagem, no máximo.
    pub const CONVERSATIONS_MAX: usize = 200;
    /// Conversas na listagem quando a interface não diz quantas quer.
    pub const CONVERSATIONS_DEFAULT: usize = 50;
}

/// Tira os espaços das pontas e recusa texto longo demais ou com caractere de controle
/// (o texto de várias linhas pode ter quebras de linha e tabulação).
fn clean(label: &str, text: &str, max: usize, multiline: bool) -> Result<String, String> {
    let text = text.trim();
    if text
        .chars()
        .any(|c| c.is_control() && !(multiline && matches!(c, '\n' | '\r' | '\t')))
    {
        return Err(format!(
            "{label} tem caracteres que não podem ser gravados."
        ));
    }
    let n = text.chars().count();
    if n > max {
        return Err(format!(
            "{label} passa do limite de {max} caracteres ({n})."
        ));
    }
    Ok(text.to_owned())
}

fn required(label: &str, text: &str, max: usize) -> Result<String, String> {
    let text = clean(label, text, max, false)?;
    if text.is_empty() {
        return Err(format!("Preencha {}.", label.to_lowercase()));
    }
    Ok(text)
}

impl MemoryDraft {
    /// Confere e normaliza o que a tela mandou (a mesma regra no backend real e no de demonstração).
    pub fn checked(self) -> Result<Self, String> {
        Ok(Self {
            id: self.id,
            project_id: self.project_id,
            title: required("O título", &self.title, limits::TITLE)?,
            body: clean("O texto", &self.body, limits::BODY, true)?,
            // as etiquetas são separadas por espaço: quebras de linha viram espaço
            tags: clean("As etiquetas", &self.tags, limits::TAGS, true)?
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        })
    }
}

impl ProjectDraft {
    /// Confere e normaliza o que a tela mandou.
    pub fn checked(self) -> Result<Self, String> {
        Ok(Self {
            id: self.id,
            name: required("O nome", &self.name, limits::PROJECT_NAME)?,
            summary: clean("O resumo", &self.summary, limits::PROJECT_SUMMARY, true)?,
        })
    }
}

impl ProfileFact {
    /// Confere e normaliza o que a tela mandou.
    pub fn checked(self) -> Result<Self, String> {
        Ok(Self {
            key: required("A chave", &self.key, limits::PROFILE_KEY)?,
            value: required("O valor", &self.value, limits::PROFILE_VALUE)?,
        })
    }
}

/// Quebra a coluna `result_ids` da auditoria (ids separados por vírgula) numa lista.
pub fn split_result_ids(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Quantas linhas da auditoria devolver.
pub fn audit_limit(asked: Option<usize>) -> usize {
    asked
        .unwrap_or(limits::AUDIT_DEFAULT)
        .clamp(1, limits::AUDIT_MAX)
}

/// Quantas conversas listar.
pub fn conversation_limit(asked: Option<usize>) -> usize {
    asked
        .unwrap_or(limits::CONVERSATIONS_DEFAULT)
        .clamp(1, limits::CONVERSATIONS_MAX)
}

/// Título de uma conversa nova: o começo do texto do usuário, em uma linha só e com até
/// [`limits::TITLE_FROM_TEXT`] caracteres (mais a reticência, se cortou).
pub fn title_from_text(text: &str) -> String {
    let flat = text
        .split_whitespace()
        .map(|word| word.chars().filter(|c| !c.is_control()).collect::<String>())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if flat.is_empty() {
        return "Nova conversa".to_owned();
    }
    if flat.chars().count() <= limits::TITLE_FROM_TEXT {
        return flat;
    }
    let cut: String = flat.chars().take(limits::TITLE_FROM_TEXT).collect();
    format!("{}…", cut.trim_end())
}

/// Confere o título que o dono digitou ao renomear.
pub fn checked_title(raw: &str) -> Result<String, String> {
    required("O título", raw, limits::CONVERSATION_TITLE)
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
    /// As memórias, da mais recente para a mais antiga.
    async fn memory_list(&self) -> Result<Vec<MemoryNote>, String>;
    /// Cria (sem `id`) ou edita (com `id`) uma memória e devolve como ficou.
    async fn memory_save(&self, draft: MemoryDraft) -> Result<MemoryNote, String>;
    /// Apaga uma memória (sem erro se ela já não existe).
    async fn memory_delete(&self, id: i64) -> Result<(), String>;
    /// Os projetos, do mais recente para o mais antigo.
    async fn project_list(&self) -> Result<Vec<ProjectNote>, String>;
    /// Cria (sem `id`) ou edita (com `id`) um projeto e devolve como ficou.
    async fn project_save(&self, draft: ProjectDraft) -> Result<ProjectNote, String>;
    /// Apaga um projeto; as memórias dele ficam sem projeto (sem erro se ele já não existe).
    async fn project_delete(&self, id: i64) -> Result<(), String>;
    /// O perfil, ordenado pela chave.
    async fn profile_get(&self) -> Result<Vec<ProfileFact>, String>;
    /// Cria ou substitui um fato do perfil e devolve como ficou.
    async fn profile_set(&self, fact: ProfileFact) -> Result<ProfileFact, String>;
    /// Apaga um fato do perfil (sem erro se ele já não existe).
    async fn profile_delete(&self, key: String) -> Result<(), String>;
    /// As leituras mais recentes da auditoria (só leitura), da mais nova para a mais antiga.
    /// `limit` vazio vale 50; o máximo é 200.
    async fn audit_recent(&self, limit: Option<usize>) -> Result<Vec<AuditItem>, String>;
    /// As conversas guardadas, da mais recente para a mais antiga. `limit` vazio vale 50; o
    /// máximo é 200.
    async fn conversation_list(
        &self,
        limit: Option<usize>,
    ) -> Result<Vec<ConversationSummary>, String>;
    /// Uma conversa com as mensagens. Erro se ela não existe.
    async fn conversation_get(&self, id: String) -> Result<ConversationDetail, String>;
    /// Troca o título e devolve como ficou. Erro se ela não existe.
    async fn conversation_rename(&self, id: String, title: String) -> Result<String, String>;
    /// Apaga a conversa e as mensagens e fecha a sessão de agente dela, se houver (sem erro se
    /// ela já não existe).
    async fn conversation_delete(&self, id: String) -> Result<(), String>;
    /// Avisos de inicialização (por exemplo, configuração inválida). Cada aviso sai uma vez só.
    async fn notices_take(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// Encerra o que ficou aberto (sessões de agente) ao fechar o app.
    async fn shutdown(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_are_trimmed_and_checked() {
        let m = MemoryDraft {
            title: "  Bolo ".into(),
            body: "  a\nb  ".into(),
            tags: " x \n y\tz ".into(),
            ..MemoryDraft::default()
        }
        .checked()
        .unwrap();
        assert_eq!(
            (m.title.as_str(), m.body.as_str(), m.tags.as_str()),
            ("Bolo", "a\nb", "x y z")
        );
        assert!(
            MemoryDraft::default().checked().is_err(),
            "título obrigatório"
        );
        let long = "é".repeat(limits::TITLE + 1);
        let err = MemoryDraft {
            title: long,
            ..MemoryDraft::default()
        }
        .checked()
        .unwrap_err();
        assert!(err.contains("200"), "{err}");
        assert!(ProjectDraft::default().checked().is_err());
        assert!(
            ProfileFact {
                key: "k".into(),
                value: String::new()
            }
            .checked()
            .is_err()
        );
        assert!(
            ProfileFact {
                key: "k\u{1b}".into(),
                value: "v".into()
            }
            .checked()
            .is_err()
        );
    }

    #[test]
    fn result_ids_become_a_list() {
        assert_eq!(split_result_ids("1, 2 ,,a_b"), ["1", "2", "a_b"]);
        assert!(split_result_ids("").is_empty());
        assert_eq!(split_result_ids("1,…"), ["1", "…"]);
    }

    #[test]
    fn titles_are_short_single_lines() {
        assert_eq!(title_from_text("  Olá,\n  mundo\t! "), "Olá, mundo !");
        assert_eq!(title_from_text(" \n "), "Nova conversa");
        let title = title_from_text(&"a".repeat(100));
        assert_eq!(title.chars().count(), limits::TITLE_FROM_TEXT + 1);
        assert!(title.ends_with('…'));
        assert_eq!(title_from_text(&"b".repeat(60)), "b".repeat(60));
        assert_eq!(checked_title("  x  ").unwrap(), "x");
        assert!(checked_title("  ").is_err());
        assert!(checked_title("a\u{1b}").is_err());
        assert!(checked_title(&"c".repeat(101)).is_err());
        assert_eq!(conversation_limit(None), 50);
        assert_eq!(conversation_limit(Some(0)), 1);
        assert_eq!(conversation_limit(Some(9999)), 200);
    }

    #[test]
    fn the_audit_limit_is_clamped() {
        assert_eq!(audit_limit(None), limits::AUDIT_DEFAULT);
        assert_eq!(audit_limit(Some(0)), 1);
        assert_eq!(audit_limit(Some(7)), 7);
        assert_eq!(audit_limit(Some(100_000)), limits::AUDIT_MAX);
    }
}

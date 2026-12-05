//! Cliente do servidor local de IA (edge): modelos, chat em streaming e status.
//!
//! O edge fala OpenAI Chat Completions em `base_url` (por padrão `http://127.0.0.1:18090`)
//! e publica o status no plano de controle, sem credencial (porta seguinte, `18091`).
//! O monitor do servidor (`cia-monitor`) fica 5 portas acima do edge (`18095`).

mod credential;
mod error;
mod profile;
mod sse;
mod status;
mod telemetry;
#[cfg(windows)]
mod windows_credential;

use std::collections::VecDeque;
use std::time::Duration;

use futures::stream::{self, Stream, StreamExt};
use reqwest::{Client, Response, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use credential::{CredentialSource, ENV_VAR, EnvCredential};
pub use error::{EdgeError, Result, parse_context_overflow};
pub use profile::{
    CiaContext, CiaModes, CiaProfile, CiaReasoning, ContextTier, ModeEffort, ModeProfile,
    SamplingSet, tier_name,
};
pub use sse::SseParser;
pub use status::{EdgeStatus, GateStatus, ModelStatus, Reloading};
pub use telemetry::{FinishedRequest, Inference, LiveRequest, MonitorClient};
#[cfg(windows)]
pub use windows_credential::{CLAUDE_GATEWAY_TARGET, INFERENCE_TARGET, WindowsCredential};

/// Rótulo enviado em `X-CIA-Client`: o servidor o usa para dizer quem segura a vaga.
pub const CLIENT_LABEL: &str = "ia-sh";

/// Um modelo de `GET /v1/models`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    /// Janela de contexto, quando o servidor informa.
    #[serde(default)]
    pub context_length: Option<u32>,
    #[serde(default)]
    pub owned_by: Option<String>,
    /// Nome para exibir, quando o servidor informa.
    #[serde(default)]
    pub display_name: Option<String>,
    /// O que o perfil do modelo sabe fazer (ausente em servidores antigos: tudo `false`).
    #[serde(default)]
    pub capabilities: ModelCapabilities,
    /// Perfil do modelo (degraus de contexto e padrões por modo). Ausente em servidores
    /// antigos: use [`fixed_tier`](Self::fixed_tier).
    #[serde(default)]
    pub cia: Option<CiaProfile>,
}

impl ModelInfo {
    /// Degrau único para um modelo sem bloco `cia`, a partir de `context_length`.
    ///
    /// A saída máxima é metade da janela, limitada a 8192, e a compactação começa em 80% dela.
    /// Devolve `None` quando o servidor não informa a janela.
    pub fn fixed_tier(&self) -> Option<ContextTier> {
        let tokens = self.context_length.filter(|n| *n > 0)?;
        Some(ContextTier {
            name: tier_name(tokens),
            tokens,
            max_output_tokens: (tokens / 2).min(8192),
            compact_threshold_tokens: (u64::from(tokens) * 4 / 5) as u32,
            experimental: false,
            admissible: true,
        })
    }

    /// Os degraus do modelo: os do bloco `cia` ou, sem ele, o degrau fixo.
    pub fn context_tiers(&self) -> Vec<ContextTier> {
        match &self.cia {
            Some(cia) if !cia.context.tiers.is_empty() => cia.context.tiers.clone(),
            _ => self.fixed_tier().into_iter().collect(),
        }
    }
}

/// Capacidades qualificadas de um modelo (`capabilities` de `/v1/models`).
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ModelCapabilities {
    pub function_calling: bool,
    pub reasoning: bool,
    pub streaming: bool,
    pub structured_output: bool,
    /// O modelo lê imagens (o servidor carrega o projetor de visão dele).
    pub vision: bool,
}

/// Uma mensagem da conversa (`role`: `system`, `user` ou `assistant`).
///
/// Sem `parts`, o corpo leva `content` como texto. Com `parts`, `content` vira a lista do
/// formato OpenAI: as partes na ordem, e o texto por último.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    /// Partes que vão antes do texto (imagens e as legendas delas).
    pub parts: Vec<ContentPart>,
}

impl ChatMessage {
    /// Mensagem só de texto.
    pub fn text(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.to_owned(),
            content: content.into(),
            parts: Vec::new(),
        }
    }
}

/// Uma parte de mensagem com imagem.
#[derive(Clone, Debug, PartialEq)]
pub enum ContentPart {
    /// Texto (por exemplo, a legenda dos quadros de um vídeo).
    Text(String),
    /// Imagem como data URL (`data:image/jpeg;base64,...`).
    Image(String),
}

impl Serialize for ContentPart {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Text(text) => serde_json::json!({ "type": "text", "text": text }),
            Self::Image(url) => {
                serde_json::json!({ "type": "image_url", "image_url": { "url": url } })
            }
        }
        .serialize(serializer)
    }
}

impl Serialize for ChatMessage {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut out = serializer.serialize_struct("ChatMessage", 2)?;
        out.serialize_field("role", &self.role)?;
        if self.parts.is_empty() {
            out.serialize_field("content", &self.content)?;
        } else {
            let mut parts = self.parts.clone();
            if !self.content.is_empty() {
                parts.push(ContentPart::Text(self.content.clone()));
            }
            out.serialize_field("content", &parts)?;
        }
        out.end()
    }
}

/// Pedido de chat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub reasoning_effort: Option<String>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    /// Contexto pedido (`auto` ou o nome de um degrau), enviado em `X-CIA-Context`.
    pub context: Option<String>,
    /// Linha pronta de `X-CIA-Sampling`, enviada como está. Nunca vai para log.
    pub sampling_header: Option<String>,
}

/// Evento do streaming de chat.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatEvent {
    /// Trecho da resposta.
    Content(String),
    /// Trecho do raciocínio (`reasoning_content` do llama.cpp).
    Reasoning(String),
    /// Contexto que atendeu o pedido (`X-CIA-Context-*`). É o primeiro evento do stream e só
    /// sai quando o servidor manda algum dos cabeçalhos.
    Context {
        /// Degrau que atendeu (`64k`).
        tier: Option<String>,
        /// Tokens desse degrau.
        window: Option<u32>,
        /// `none`, `cold`, `switch`, `grow` ou `retry-grow`.
        event: Option<String>,
    },
    /// Contagem de tokens, enviada perto do fim.
    Usage {
        prompt_tokens: u32,
        completion_tokens: u32,
    },
    /// Fim da resposta, com o motivo informado pelo servidor.
    Done { finish_reason: Option<String> },
}

#[derive(Serialize)]
struct StreamOptions {
    include_usage: bool,
}

#[derive(Serialize)]
struct WireRequest<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    stream_options: StreamOptions,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

/// Cliente HTTP do edge.
#[derive(Clone, Debug)]
pub struct EdgeClient {
    http: Client,
    base_url: Url,
    status_url: Url,
    api_key: Option<String>,
}

const SHORT_TIMEOUT: Duration = Duration::from_secs(10);

impl EdgeClient {
    /// Cria o cliente. `base_url` é a raiz do edge (ex.: `http://127.0.0.1:18090`).
    ///
    /// Em endereços de loopback o proxy do sistema é ignorado. O status é lido na
    /// porta seguinte à da API; use [`with_status_url`](Self::with_status_url) para mudar.
    pub fn new(base_url: &str, api_key: Option<String>) -> Result<Self> {
        let base_url = parse_url(base_url)?;
        let mut status_url = base_url.clone();
        if let Some(port) = base_url.port_or_known_default() {
            let _ = status_url.set_port(Some(port.saturating_add(1)));
        }
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            "x-cia-client",
            reqwest::header::HeaderValue::from_static(CLIENT_LABEL),
        );
        let mut builder = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .default_headers(headers);
        if is_loopback(&base_url) {
            builder = builder.no_proxy();
        }
        Ok(Self {
            http: builder.build()?,
            base_url,
            status_url,
            api_key: api_key.filter(|k| !k.is_empty()),
        })
    }

    /// Cria o cliente buscando a chave numa [`CredentialSource`].
    pub fn with_credentials(base_url: &str, source: &dyn CredentialSource) -> Result<Self> {
        Self::new(base_url, source.api_key()?)
    }

    /// Raiz do plano de controle (status e telemetria), sem a barra final.
    pub fn control_url(&self) -> String {
        self.status_url.as_str().trim_end_matches('/').to_owned()
    }

    /// Raiz da API (rotas OpenAI e Anthropic), sem a barra final.
    pub fn api_url(&self) -> String {
        self.base_url.as_str().trim_end_matches('/').to_owned()
    }

    /// Define a raiz do plano de controle, de onde sai `/api/v1/status`.
    pub fn with_status_url(mut self, status_url: &str) -> Result<Self> {
        self.status_url = parse_url(status_url)?;
        Ok(self)
    }

    fn authed(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(key) => req.bearer_auth(key),
            None => req,
        }
    }

    /// Lista os modelos (`GET /v1/models`).
    pub async fn list_models(&self) -> Result<Vec<ModelInfo>> {
        #[derive(Deserialize)]
        struct List {
            data: Vec<ModelInfo>,
        }
        let resp = self
            .authed(self.http.get(join(&self.base_url, "/v1/models")))
            .timeout(SHORT_TIMEOUT)
            .send()
            .await?;
        let list: List = check(resp)
            .await?
            .json()
            .await
            .map_err(|e| EdgeError::Protocol(format!("lista de modelos ilegível: {e}")))?;
        Ok(list.data)
    }

    /// Lê o estado do edge (`GET /api/v1/status`).
    pub async fn status(&self) -> Result<EdgeStatus> {
        let resp = self
            .http
            .get(join(&self.status_url, "/api/v1/status"))
            .timeout(SHORT_TIMEOUT)
            .send()
            .await?;
        let raw: Value = check(resp)
            .await?
            .json()
            .await
            .map_err(|e| EdgeError::Protocol(format!("status ilegível: {e}")))?;
        EdgeStatus::from_json(raw).map_err(|e| EdgeError::Protocol(format!("status ilegível: {e}")))
    }

    /// Lê a telemetria das requisições (`GET /api/v1/inference`): as que seguram a vaga agora
    /// e as últimas terminadas. Fica no plano de controle, sem credencial.
    pub async fn inference(&self) -> Result<Inference> {
        let resp = self
            .http
            .get(join(&self.status_url, "/api/v1/inference"))
            .timeout(SHORT_TIMEOUT)
            .send()
            .await?;
        let raw: Value = check(resp)
            .await?
            .json()
            .await
            .map_err(|e| EdgeError::Protocol(format!("telemetria ilegível: {e}")))?;
        Ok(Inference::from_json(&raw))
    }

    /// Conversa em streaming (`POST /v1/chat/completions`, `stream: true`).
    ///
    /// A requisição só sai no primeiro `poll`. Soltar o stream cancela a conexão
    /// (o servidor repassa o cancelamento ao modelo).
    pub fn chat_stream(
        &self,
        request: ChatRequest,
    ) -> stream::BoxStream<'static, Result<ChatEvent>> {
        let client = self.clone();
        let send = async move {
            let body = WireRequest {
                model: &request.model,
                messages: &request.messages,
                stream: true,
                stream_options: StreamOptions {
                    include_usage: true,
                },
                reasoning_effort: request.reasoning_effort.as_deref(),
                max_tokens: request.max_tokens,
                temperature: request.temperature,
            };
            let url = join(&client.base_url, "/v1/chat/completions");
            let mut req = client.authed(client.http.post(url)).json(&body);
            if let Some(context) = request.context.as_deref() {
                req = req.header("x-cia-context", header_value(context, "X-CIA-Context")?);
            }
            if let Some(line) = request.sampling_header.as_deref() {
                req = req.header("x-cia-sampling", header_value(line, "X-CIA-Sampling")?);
            }
            let resp = req.send().await?;
            check(resp).await
        };
        stream::once(send)
            .flat_map(|first| match first {
                Ok(resp) => events(resp).left_stream(),
                Err(e) => stream::once(std::future::ready(Err(e))).right_stream(),
            })
            .boxed()
    }
}

fn parse_url(raw: &str) -> Result<Url> {
    Url::parse(raw.trim_end_matches('/'))
        .map_err(|e| EdgeError::Protocol(format!("endereço inválido: {e}")))
}

fn join(root: &Url, path: &str) -> String {
    format!("{}{}", root.as_str().trim_end_matches('/'), path)
}

/// Valor de cabeçalho validado; o erro nunca repete o valor (o de amostragem não vai a log).
fn header_value(value: &str, name: &str) -> Result<reqwest::header::HeaderValue> {
    reqwest::header::HeaderValue::from_str(value)
        .map_err(|_| EdgeError::Protocol(format!("valor inválido para o cabeçalho {name}")))
}

/// Lê os cabeçalhos `X-CIA-Context-*` da resposta.
fn context_event(resp: &Response) -> Option<ChatEvent> {
    let text = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let tier = text("x-cia-context-tier");
    let window = text("x-cia-context-window").and_then(|w| w.parse::<u32>().ok());
    let event = text("x-cia-context-event");
    (tier.is_some() || window.is_some() || event.is_some()).then_some(ChatEvent::Context {
        tier,
        window,
        event,
    })
}

fn is_loopback(url: &Url) -> bool {
    match url.host_str() {
        Some("localhost") => true,
        Some(h) => h
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback()),
        None => false,
    }
}

/// Converte respostas de erro em [`EdgeError`]; passa as de sucesso.
async fn check(resp: Response) -> Result<Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let retry_after = resp
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<u64>().ok());
    let text = resp.text().await.unwrap_or_default();
    if status == StatusCode::BAD_REQUEST
        && let Some(overflow) = error::parse_context_overflow(&text)
    {
        return Err(overflow);
    }
    if status == StatusCode::SERVICE_UNAVAILABLE
        && let Some(message) = error::parse_capacity(&text)
    {
        return Err(EdgeError::Capacity { message });
    }
    let body = error::excerpt(&text);
    let code = status.as_u16();
    Err(match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => EdgeError::Credential,
        StatusCode::TOO_MANY_REQUESTS => EdgeError::Busy {
            retry_after_s: retry_after,
        },
        s if s.is_server_error() => EdgeError::Server { status: code, body },
        _ => EdgeError::Rejected { status: code, body },
    })
}

struct Decoder {
    body: stream::BoxStream<'static, reqwest::Result<bytes::Bytes>>,
    parser: SseParser,
    pending: VecDeque<Result<ChatEvent>>,
    finish_reason: Option<String>,
    ended: bool,
}

impl Decoder {
    /// Trata um evento SSE; devolve `true` ao ver `[DONE]`.
    fn event(&mut self, data: &str) -> bool {
        let data = data.trim();
        if data == "[DONE]" {
            self.finish();
            return true;
        }
        match serde_json::from_str::<Value>(data) {
            Ok(v) => self.chunk(&v),
            Err(e) => self
                .pending
                .push_back(Err(EdgeError::Protocol(format!("pedaço ilegível: {e}")))),
        }
        false
    }

    fn chunk(&mut self, v: &Value) {
        if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
            if let Some(overflow) = error::context_overflow_in(v) {
                self.pending.push_back(Err(overflow));
                return;
            }
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("erro sem mensagem");
            self.pending.push_back(Err(EdgeError::Server {
                status: 200,
                body: error::excerpt(msg),
            }));
            return;
        }
        if let Some(choice) = v.pointer("/choices/0") {
            let text = |key: &str| {
                choice
                    .pointer(&format!("/delta/{key}"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            };
            if let Some(r) = text("reasoning_content") {
                self.pending.push_back(Ok(ChatEvent::Reasoning(r)));
            }
            if let Some(c) = text("content") {
                self.pending.push_back(Ok(ChatEvent::Content(c)));
            }
            if let Some(f) = choice.get("finish_reason").and_then(Value::as_str) {
                self.finish_reason = Some(f.to_owned());
            }
        }
        if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
            let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
            self.pending.push_back(Ok(ChatEvent::Usage {
                prompt_tokens: n("prompt_tokens"),
                completion_tokens: n("completion_tokens"),
            }));
        }
    }

    fn finish(&mut self) {
        self.ended = true;
        self.pending.push_back(Ok(ChatEvent::Done {
            finish_reason: self.finish_reason.take(),
        }));
    }
}

fn events(resp: Response) -> impl Stream<Item = Result<ChatEvent>> {
    let state = Decoder {
        pending: context_event(&resp).into_iter().map(Ok).collect(),
        body: resp.bytes_stream().boxed(),
        parser: SseParser::new(),
        finish_reason: None,
        ended: false,
    };
    stream::unfold(state, |mut d| async move {
        loop {
            if let Some(item) = d.pending.pop_front() {
                return Some((item, d));
            }
            if d.ended {
                return None;
            }
            match d.body.next().await {
                Some(Ok(bytes)) => {
                    for data in d.parser.push(&bytes) {
                        if d.event(&data) {
                            break;
                        }
                    }
                }
                Some(Err(e)) => {
                    d.ended = true;
                    d.pending.push_back(Err(e.into()));
                }
                None => {
                    if let Some(data) = d.parser.finish() {
                        d.event(&data);
                    }
                    if !d.ended {
                        if d.finish_reason.is_some() {
                            d.finish();
                        } else {
                            d.ended = true;
                            d.pending.push_back(Err(EdgeError::Protocol(
                                "a conexão terminou antes do fim da resposta".into(),
                            )));
                        }
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modelo_do_servidor_novo_traz_nome_contexto_e_capacidades() {
        let m: ModelInfo = serde_json::from_value(serde_json::json!({
            "id": "qwen", "object": "model", "owned_by": "cia", "display_name": "Qwen 3.8",
            "context_length": 65536,
            "capabilities": { "function_calling": true, "streaming": true }
        }))
        .unwrap();
        assert_eq!(m.display_name.as_deref(), Some("Qwen 3.8"));
        assert_eq!(m.context_length, Some(65536));
        assert!(m.capabilities.function_calling && !m.capabilities.reasoning);
        assert!(
            !m.capabilities.vision,
            "sem o campo, o modelo não lê imagens"
        );
        assert_eq!(m.cia, None);
    }

    #[test]
    fn uma_mensagem_com_imagens_vira_a_lista_de_partes_com_o_texto_por_ultimo() {
        let plain = serde_json::to_value(ChatMessage::text("user", "oi")).unwrap();
        assert_eq!(
            plain,
            serde_json::json!({ "role": "user", "content": "oi" })
        );

        let mut message = ChatMessage::text("user", "o que tem aqui?");
        message.parts = vec![
            ContentPart::Text("Vídeo praia.mp4: 2 quadros.".into()),
            ContentPart::Image("data:image/jpeg;base64,AAAA".into()),
        ];
        assert_eq!(
            serde_json::to_value(&message).unwrap(),
            serde_json::json!({ "role": "user", "content": [
                { "type": "text", "text": "Vídeo praia.mp4: 2 quadros." },
                { "type": "image_url", "image_url": { "url": "data:image/jpeg;base64,AAAA" } },
                { "type": "text", "text": "o que tem aqui?" }
            ] })
        );
        // só a imagem, sem texto: nenhuma parte de texto vazia
        message.content.clear();
        message.parts.remove(0);
        assert_eq!(
            serde_json::to_value(&message).unwrap()["content"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let m: ModelInfo = serde_json::from_value(serde_json::json!({
            "id": "qwen4", "capabilities": { "vision": true }
        }))
        .unwrap();
        assert!(m.capabilities.vision);
    }
}

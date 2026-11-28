//! Servidor de LLM falso, com roteiro fixo, para testar motores de agente sem GPU.
//!
//! Fala três formatos:
//! - OpenAI Chat Completions: `POST /v1/chat/completions` (OpenCode, Hermes);
//! - Anthropic Messages: `POST /v1/messages` e `/v1/messages/count_tokens` (Claude Agent);
//! - OpenAI Responses: `POST /v1/responses` (Codex).
//!
//! O roteiro é o mesmo nos três ([`decide`]):
//! - requisição sem ferramentas (título, resumo): texto curto;
//! - a última entrada é resultado de ferramenta: o texto final;
//! - cenário `Text`: responde `TEXT_REPLY`;
//! - cenário `WriteFile`: chama a ferramenta de escrita do motor para criar `ola.txt` no
//!   workspace (`write`, `Write`, `write_file`; no Codex, `apply_patch` ou `exec_command`).
//!
//! Toda requisição fica gravada em [`MockServer::requests`]; as rotas desconhecidas também,
//! e respondem 404.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{Method, StatusCode, Uri};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

pub const MODEL_ID: &str = "mock-agent";
pub const TEXT_REPLY: &str = "OLA_DO_MOCK";
pub const FINAL_REPLY: &str = "Pronto: o arquivo foi criado.";
pub const TITLE_REPLY: &str = "Teste do motor";
pub const FILE_NAME: &str = "ola.txt";
pub const FILE_CONTENT: &str = "olá do IA_SH_2\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Text,
    WriteFile,
}

#[derive(Clone, Debug)]
pub struct MockConfig {
    pub workspace: PathBuf,
    pub scenario: Scenario,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Chat,
    Anthropic,
    Responses,
}

/// Uma ferramenta oferecida pelo motor: nome, tipo (`function` ou `custom`) e o esquema
/// JSON dos parâmetros (vazio para ferramentas `custom`).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub kind: String,
    pub schema: Value,
}

/// O que o roteiro decidiu responder.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Text(String),
    /// Chamada de ferramenta com argumentos JSON.
    ToolCall {
        name: String,
        arguments: Value,
    },
    /// Chamada de ferramenta `custom` (texto livre), usada pelo `apply_patch` do Codex.
    CustomToolCall {
        name: String,
        input: String,
    },
}

/// Uma requisição recebida.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub method: String,
    pub path: String,
    pub wire: Option<Wire>,
    pub body: Value,
}

struct Shared {
    config: MockConfig,
    requests: Arc<Mutex<Vec<Recorded>>>,
}

pub struct MockServer {
    pub addr: SocketAddr,
    pub requests: Arc<Mutex<Vec<Recorded>>>,
    task: tokio::task::JoinHandle<()>,
}

impl MockServer {
    /// URL base terminada em `/v1` (OpenAI, Codex, Hermes).
    pub fn base_url(&self) -> String {
        format!("http://{}/v1", self.addr)
    }

    /// URL base sem `/v1` (o SDK Anthropic acrescenta `/v1/messages`).
    pub fn root_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn recorded(&self) -> Vec<Recorded> {
        self.requests.lock().expect("requests lock").clone()
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Sobe o servidor numa porta livre de 127.0.0.1.
pub async fn start(config: MockConfig) -> anyhow::Result<MockServer> {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::new(Shared {
        config,
        requests: requests.clone(),
    });
    let app = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat))
        .route("/v1/messages", post(anthropic))
        .route("/v1/messages/count_tokens", post(count_tokens))
        .route("/v1/responses", post(responses))
        .fallback(unknown)
        .with_state(shared);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    Ok(MockServer {
        addr,
        requests,
        task,
    })
}

fn record(shared: &Shared, path: &str, wire: Option<Wire>, body: &Value) {
    shared
        .requests
        .lock()
        .expect("requests lock")
        .push(Recorded {
            method: "POST".into(),
            path: path.into(),
            wire,
            body: body.clone(),
        });
}

async fn unknown(State(shared): State<Arc<Shared>>, method: Method, uri: Uri) -> Response {
    shared
        .requests
        .lock()
        .expect("requests lock")
        .push(Recorded {
            method: method.to_string(),
            path: uri.path().to_string(),
            wire: None,
            body: Value::Null,
        });
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": { "type": "not_found", "message": "rota sem roteiro no mock" } })),
    )
        .into_response()
}

async fn models() -> Json<Value> {
    Json(json!({
        "object": "list",
        "data": [{ "id": MODEL_ID, "object": "model", "created": 0, "owned_by": "mock",
                   "type": "model", "display_name": "Mock Agent" }]
    }))
}

async fn count_tokens(State(shared): State<Arc<Shared>>, Json(body): Json<Value>) -> Json<Value> {
    record(
        &shared,
        "/v1/messages/count_tokens",
        Some(Wire::Anthropic),
        &body,
    );
    Json(json!({ "input_tokens": weigh(Wire::Anthropic, &body).approx_tokens().max(1) }))
}

fn sse(events: Vec<Event>) -> Response {
    Sse::new(tokio_stream::iter(
        events.into_iter().map(Ok::<Event, Infallible>),
    ))
    .into_response()
}

fn wants_stream(body: &Value) -> bool {
    body.get("stream").and_then(Value::as_bool).unwrap_or(false)
}

/// Lê as ferramentas oferecidas, conforme o formato.
pub fn tools_of(wire: Wire, body: &Value) -> Vec<ToolSpec> {
    let list = body
        .get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    list.iter()
        .filter_map(|t| match wire {
            Wire::Chat => Some(ToolSpec {
                name: t.pointer("/function/name")?.as_str()?.into(),
                kind: "function".into(),
                schema: t
                    .pointer("/function/parameters")
                    .cloned()
                    .unwrap_or(Value::Null),
            }),
            Wire::Anthropic => Some(ToolSpec {
                name: t.get("name")?.as_str()?.into(),
                kind: "function".into(),
                schema: t.get("input_schema").cloned().unwrap_or(Value::Null),
            }),
            Wire::Responses => Some(ToolSpec {
                name: t.get("name")?.as_str()?.into(),
                kind: t
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("function")
                    .into(),
                schema: t.get("parameters").cloned().unwrap_or(Value::Null),
            }),
        })
        .collect()
}

/// A última entrada da conversa é resultado de ferramenta?
pub fn after_tool_result(wire: Wire, body: &Value) -> bool {
    match wire {
        Wire::Chat => {
            body.get("messages")
                .and_then(Value::as_array)
                .and_then(|m| m.last())
                .and_then(|m| m.get("role"))
                .and_then(Value::as_str)
                == Some("tool")
        }
        Wire::Anthropic => body
            .get("messages")
            .and_then(Value::as_array)
            .and_then(|m| m.last())
            .and_then(|m| m.get("content"))
            .and_then(Value::as_array)
            .is_some_and(|blocks| {
                blocks
                    .iter()
                    .any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
            }),
        Wire::Responses => body
            .get("input")
            .and_then(Value::as_array)
            .and_then(|items| items.last())
            .and_then(|i| i.get("type"))
            .and_then(Value::as_str)
            .is_some_and(|t| t.ends_with("_call_output")),
    }
}

/// Preenche os argumentos de uma ferramenta de escrita a partir do esquema: o que parece
/// caminho recebe o caminho absoluto de `ola.txt`; o que parece conteúdo recebe o texto.
pub fn fill_write_args(schema: &Value, file_path: &str) -> Value {
    let mut args = serde_json::Map::new();
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        for name in props.keys() {
            let lower = name.to_lowercase();
            if lower.contains("path") || lower == "file" || lower.contains("filename") {
                args.insert(name.clone(), json!(file_path));
            } else if lower.contains("content") || lower == "text" || lower == "data" {
                args.insert(name.clone(), json!(FILE_CONTENT));
            }
        }
    }
    Value::Object(args)
}

/// Patch do Codex que cria `ola.txt` (caminho relativo ao workspace).
pub fn codex_patch() -> String {
    let body: String = FILE_CONTENT.lines().map(|l| format!("+{l}\n")).collect();
    format!("*** Begin Patch\n*** Add File: {FILE_NAME}\n{body}*** End Patch\n")
}

/// Ferramenta de escrita de arquivo: `write`/`Write` (OpenCode, Claude), `write_file`
/// (Hermes) ou algo com `write_file` no nome. Nunca `write_stdin` nem `TodoWrite`.
fn write_tool(tools: &[ToolSpec]) -> Option<&ToolSpec> {
    let exact = ["write", "write_file"];
    tools
        .iter()
        .find(|t| exact.contains(&t.name.to_lowercase().as_str()))
        .or_else(|| {
            tools
                .iter()
                .find(|t| t.name.to_lowercase().contains("write_file"))
        })
}

/// Comando PowerShell que cria `ola.txt` em UTF-8 sem BOM (para o `exec_command` do Codex).
pub fn powershell_write_command(file_path: &str) -> String {
    let content = FILE_CONTENT.trim_end_matches('\n');
    format!("[System.IO.File]::WriteAllText('{file_path}', \"{content}`n\")")
}

/// Aplica o roteiro. É pura, para poder ser testada sem rede.
pub fn decide(config: &MockConfig, tools: &[ToolSpec], after_tool: bool) -> Reply {
    if tools.is_empty() {
        return Reply::Text(TITLE_REPLY.into());
    }
    if after_tool {
        return Reply::Text(FINAL_REPLY.into());
    }
    match config.scenario {
        Scenario::Text => Reply::Text(TEXT_REPLY.into()),
        Scenario::WriteFile => {
            let path = config.workspace.join(FILE_NAME);
            let path = path.to_string_lossy();
            if let Some(tool) = write_tool(tools) {
                return Reply::ToolCall {
                    name: tool.name.clone(),
                    arguments: fill_write_args(&tool.schema, &path),
                };
            }
            if let Some(tool) = tools.iter().find(|t| t.name == "apply_patch") {
                return if tool.kind == "custom" {
                    Reply::CustomToolCall {
                        name: tool.name.clone(),
                        input: codex_patch(),
                    }
                } else {
                    Reply::ToolCall {
                        name: tool.name.clone(),
                        arguments: json!({ "input": codex_patch() }),
                    }
                };
            }
            if let Some(tool) = tools.iter().find(|t| t.name == "exec_command") {
                return Reply::ToolCall {
                    name: tool.name.clone(),
                    arguments: json!({
                        "cmd": powershell_write_command(&path),
                        "sandbox_permissions": "require_escalated",
                        "justification": "Posso criar o arquivo ola.txt no diretório de trabalho?",
                    }),
                };
            }
            let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
            Reply::Text(format!(
                "sem ferramenta de escrita; ferramentas: {}",
                names.join(",")
            ))
        }
    }
}

// ---------------------------------------------------------------- OpenAI Chat Completions

async fn chat(State(shared): State<Arc<Shared>>, Json(body): Json<Value>) -> Response {
    record(&shared, "/v1/chat/completions", Some(Wire::Chat), &body);
    let reply = decide(
        &shared.config,
        &tools_of(Wire::Chat, &body),
        after_tool_result(Wire::Chat, &body),
    );
    if wants_stream(&body) {
        let include_usage = body
            .pointer("/stream_options/include_usage")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        sse(chat_stream(&reply, include_usage)
            .into_iter()
            .map(|c| Event::default().data(c))
            .collect())
    } else {
        Json(chat_full(&reply)).into_response()
    }
}

fn chat_chunk(delta: Value, finish: Option<&str>) -> String {
    json!({
        "id": "chatcmpl-mock", "object": "chat.completion.chunk", "created": 0, "model": MODEL_ID,
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }]
    })
    .to_string()
}

fn chat_tool_call(name: &str, arguments: &str) -> Value {
    json!({ "index": 0, "id": "call_mock_1", "type": "function",
            "function": { "name": name, "arguments": arguments } })
}

pub fn chat_stream(reply: &Reply, include_usage: bool) -> Vec<String> {
    let mut out = vec![chat_chunk(
        json!({ "role": "assistant", "content": "" }),
        None,
    )];
    match reply {
        Reply::Text(text) => {
            out.push(chat_chunk(json!({ "content": text }), None));
            out.push(chat_chunk(json!({}), Some("stop")));
        }
        Reply::ToolCall { name, arguments } => {
            out.push(chat_chunk(
                json!({ "tool_calls": [chat_tool_call(name, &arguments.to_string())] }),
                None,
            ));
            out.push(chat_chunk(json!({}), Some("tool_calls")));
        }
        Reply::CustomToolCall { name, input } => {
            out.push(chat_chunk(
                json!({ "tool_calls": [chat_tool_call(name, &json!({ "input": input }).to_string())] }),
                None,
            ));
            out.push(chat_chunk(json!({}), Some("tool_calls")));
        }
    }
    if include_usage {
        out.push(
            json!({ "id": "chatcmpl-mock", "object": "chat.completion.chunk", "created": 0,
                    "model": MODEL_ID, "choices": [], "usage": usage_openai() })
            .to_string(),
        );
    }
    out.push("[DONE]".into());
    out
}

fn usage_openai() -> Value {
    json!({ "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 })
}

fn chat_full(reply: &Reply) -> Value {
    let (message, finish) = match reply {
        Reply::Text(text) => (json!({ "role": "assistant", "content": text }), "stop"),
        Reply::ToolCall { name, arguments } => (
            json!({ "role": "assistant", "content": null,
                    "tool_calls": [chat_tool_call(name, &arguments.to_string())] }),
            "tool_calls",
        ),
        Reply::CustomToolCall { name, input } => (
            json!({ "role": "assistant", "content": null,
                    "tool_calls": [chat_tool_call(name, &json!({ "input": input }).to_string())] }),
            "tool_calls",
        ),
    };
    json!({
        "id": "chatcmpl-mock", "object": "chat.completion", "created": 0, "model": MODEL_ID,
        "choices": [{ "index": 0, "message": message, "finish_reason": finish }],
        "usage": usage_openai()
    })
}

// ---------------------------------------------------------------- Anthropic Messages

async fn anthropic(State(shared): State<Arc<Shared>>, Json(body): Json<Value>) -> Response {
    record(&shared, "/v1/messages", Some(Wire::Anthropic), &body);
    let reply = decide(
        &shared.config,
        &tools_of(Wire::Anthropic, &body),
        after_tool_result(Wire::Anthropic, &body),
    );
    let model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(MODEL_ID)
        .to_string();
    if wants_stream(&body) {
        sse(anthropic_stream(&reply, &model)
            .into_iter()
            .map(|(name, data)| Event::default().event(name).data(data.to_string()))
            .collect())
    } else {
        Json(anthropic_full(&reply, &model)).into_response()
    }
}

fn anthropic_block(reply: &Reply) -> (Value, &'static str) {
    match reply {
        Reply::Text(text) => (json!({ "type": "text", "text": text }), "end_turn"),
        Reply::ToolCall { name, arguments } => (
            json!({ "type": "tool_use", "id": "toolu_mock_1", "name": name, "input": arguments }),
            "tool_use",
        ),
        Reply::CustomToolCall { name, input } => (
            json!({ "type": "tool_use", "id": "toolu_mock_1", "name": name,
                    "input": { "input": input } }),
            "tool_use",
        ),
    }
}

pub fn anthropic_stream(reply: &Reply, model: &str) -> Vec<(&'static str, Value)> {
    let (block, stop) = anthropic_block(reply);
    let mut out = vec![(
        "message_start",
        json!({ "type": "message_start", "message": {
            "id": "msg_mock", "type": "message", "role": "assistant", "model": model,
            "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": { "input_tokens": 1, "output_tokens": 1 } } }),
    )];
    if block["type"] == "text" {
        out.push((
            "content_block_start",
            json!({ "type": "content_block_start", "index": 0,
                    "content_block": { "type": "text", "text": "" } }),
        ));
        out.push((
            "content_block_delta",
            json!({ "type": "content_block_delta", "index": 0,
                    "delta": { "type": "text_delta", "text": block["text"] } }),
        ));
    } else {
        out.push((
            "content_block_start",
            json!({ "type": "content_block_start", "index": 0, "content_block": {
                "type": "tool_use", "id": block["id"], "name": block["name"], "input": {} } }),
        ));
        out.push((
            "content_block_delta",
            json!({ "type": "content_block_delta", "index": 0,
                    "delta": { "type": "input_json_delta", "partial_json": block["input"].to_string() } }),
        ));
    }
    out.push((
        "content_block_stop",
        json!({ "type": "content_block_stop", "index": 0 }),
    ));
    out.push((
        "message_delta",
        json!({ "type": "message_delta",
                "delta": { "stop_reason": stop, "stop_sequence": null },
                "usage": { "output_tokens": 1 } }),
    ));
    out.push(("message_stop", json!({ "type": "message_stop" })));
    out
}

fn anthropic_full(reply: &Reply, model: &str) -> Value {
    let (block, stop) = anthropic_block(reply);
    json!({
        "id": "msg_mock", "type": "message", "role": "assistant", "model": model,
        "content": [block], "stop_reason": stop, "stop_sequence": null,
        "usage": { "input_tokens": 1, "output_tokens": 1 }
    })
}

// ---------------------------------------------------------------- OpenAI Responses

async fn responses(State(shared): State<Arc<Shared>>, Json(body): Json<Value>) -> Response {
    record(&shared, "/v1/responses", Some(Wire::Responses), &body);
    let reply = decide(
        &shared.config,
        &tools_of(Wire::Responses, &body),
        after_tool_result(Wire::Responses, &body),
    );
    if wants_stream(&body) {
        sse(responses_stream(&reply)
            .into_iter()
            .map(|data| {
                let name = data["type"].as_str().unwrap_or("message").to_string();
                Event::default().event(name).data(data.to_string())
            })
            .collect())
    } else {
        Json(responses_object(&reply, "completed")).into_response()
    }
}

fn responses_item(reply: &Reply) -> Value {
    match reply {
        Reply::Text(text) => json!({
            "id": "msg_mock", "type": "message", "role": "assistant", "status": "completed",
            "content": [{ "type": "output_text", "text": text, "annotations": [] }]
        }),
        Reply::ToolCall { name, arguments } => json!({
            "id": "fc_mock", "type": "function_call", "status": "completed",
            "call_id": "call_mock_1", "name": name, "arguments": arguments.to_string()
        }),
        Reply::CustomToolCall { name, input } => json!({
            "id": "ctc_mock", "type": "custom_tool_call", "status": "completed",
            "call_id": "call_mock_1", "name": name, "input": input
        }),
    }
}

fn responses_object(reply: &Reply, status: &str) -> Value {
    let output = if status == "completed" {
        vec![responses_item(reply)]
    } else {
        vec![]
    };
    json!({
        "id": "resp_mock", "object": "response", "created_at": 0, "status": status,
        "model": MODEL_ID, "output": output,
        "usage": { "input_tokens": 1, "input_tokens_details": { "cached_tokens": 0 },
                   "output_tokens": 1, "output_tokens_details": { "reasoning_tokens": 0 },
                   "total_tokens": 2 }
    })
}

pub fn responses_stream(reply: &Reply) -> Vec<Value> {
    let item = responses_item(reply);
    let mut added = item.clone();
    let mut out = vec![json!({ "type": "response.created", "sequence_number": 0,
                                "response": responses_object(reply, "in_progress") })];
    match reply {
        Reply::Text(text) => {
            added["status"] = json!("in_progress");
            added["content"] = json!([]);
            out.push(
                json!({ "type": "response.output_item.added", "output_index": 0, "item": added }),
            );
            out.push(
                json!({ "type": "response.output_text.delta", "item_id": "msg_mock",
                             "output_index": 0, "content_index": 0, "delta": text }),
            );
        }
        Reply::ToolCall { arguments, .. } => {
            added["status"] = json!("in_progress");
            added["arguments"] = json!("");
            out.push(
                json!({ "type": "response.output_item.added", "output_index": 0, "item": added }),
            );
            out.push(
                json!({ "type": "response.function_call_arguments.delta", "item_id": "fc_mock",
                             "output_index": 0, "delta": arguments.to_string() }),
            );
        }
        Reply::CustomToolCall { input, .. } => {
            added["status"] = json!("in_progress");
            added["input"] = json!("");
            out.push(
                json!({ "type": "response.output_item.added", "output_index": 0, "item": added }),
            );
            out.push(
                json!({ "type": "response.custom_tool_call_input.delta", "item_id": "ctc_mock",
                             "output_index": 0, "delta": input }),
            );
        }
    }
    out.push(json!({ "type": "response.output_item.done", "output_index": 0, "item": item }));
    out.push(
        json!({ "type": "response.completed", "response": responses_object(reply, "completed") }),
    );
    for (i, event) in out.iter_mut().enumerate() {
        event["sequence_number"] = json!(i);
    }
    out
}

// ---------------------------------------------------------------- peso das requisições

/// Tamanho do que o motor mandou: caracteres das instruções de sistema, número de
/// ferramentas e caracteres dos esquemas. Tokens ≈ caracteres / 4, só para comparar motores.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RequestWeight {
    pub system_chars: usize,
    pub tool_count: usize,
    pub tool_schema_chars: usize,
    pub message_count: usize,
}

impl RequestWeight {
    pub fn approx_tokens(&self) -> usize {
        (self.system_chars + self.tool_schema_chars) / 4
    }
}

fn text_len(v: Option<&Value>) -> usize {
    match v {
        Some(Value::String(s)) => s.chars().count(),
        Some(Value::Array(parts)) => parts
            .iter()
            .map(|p| match p.get("text") {
                Some(Value::String(s)) => s.chars().count(),
                _ => p.to_string().chars().count(),
            })
            .sum(),
        Some(other) => other.to_string().chars().count(),
        None => 0,
    }
}

pub fn weigh(wire: Wire, body: &Value) -> RequestWeight {
    let tools = body
        .get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let tool_schema_chars = tools.iter().map(|t| t.to_string().chars().count()).sum();
    let (system_chars, message_count) = match wire {
        Wire::Chat => {
            let messages = body
                .get("messages")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let sys = messages
                .iter()
                .filter(|m| m.get("role").and_then(Value::as_str) == Some("system"))
                .map(|m| text_len(m.get("content")))
                .sum();
            (sys, messages.len())
        }
        Wire::Anthropic => (
            text_len(body.get("system")),
            body.get("messages")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        ),
        Wire::Responses => {
            let input = body
                .get("input")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let developer: usize = input
                .iter()
                .filter(|i| {
                    matches!(
                        i.get("role").and_then(Value::as_str),
                        Some("system") | Some("developer")
                    )
                })
                .map(|i| text_len(i.get("content")))
                .sum();
            (text_len(body.get("instructions")) + developer, input.len())
        }
    };
    RequestWeight {
        system_chars,
        tool_count: tools.len(),
        tool_schema_chars,
        message_count,
    }
}

/// Peso da primeira requisição com ferramentas (a que abre a sessão de agente).
pub fn first_agent_weight(recorded: &[Recorded]) -> Option<RequestWeight> {
    recorded.iter().find_map(|r| {
        let wire = r.wire?;
        if r.path.ends_with("count_tokens") || tools_of(wire, &r.body).is_empty() {
            return None;
        }
        Some(weigh(wire, &r.body))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(scenario: Scenario) -> MockConfig {
        MockConfig {
            workspace: PathBuf::from("C:/ws"),
            scenario,
        }
    }

    fn tool(name: &str, props: &[&str]) -> ToolSpec {
        let properties: serde_json::Map<String, Value> = props
            .iter()
            .map(|p| (p.to_string(), json!({ "type": "string" })))
            .collect();
        ToolSpec {
            name: name.into(),
            kind: "function".into(),
            schema: json!({ "type": "object", "properties": properties }),
        }
    }

    #[test]
    fn sem_ferramentas_responde_titulo() {
        assert_eq!(
            decide(&cfg(Scenario::WriteFile), &[], false),
            Reply::Text(TITLE_REPLY.into())
        );
    }

    #[test]
    fn escolhe_a_ferramenta_de_escrita_de_cada_motor() {
        let c = cfg(Scenario::WriteFile);
        for (name, path_prop, content_prop) in [
            ("write", "filePath", "content"),
            ("Write", "file_path", "content"),
            ("write_file", "path", "content"),
        ] {
            let tools = [
                tool("TodoWrite", &["todos"]),
                tool(name, &[path_prop, content_prop]),
            ];
            match decide(&c, &tools, false) {
                Reply::ToolCall {
                    name: chosen,
                    arguments,
                } => {
                    assert_eq!(chosen, name);
                    assert!(arguments[path_prop].as_str().unwrap().ends_with(FILE_NAME));
                    assert_eq!(arguments[content_prop], FILE_CONTENT);
                }
                other => panic!("{name}: esperava ToolCall, veio {other:?}"),
            }
        }
    }

    #[test]
    fn codex_usa_apply_patch_custom() {
        let tools = [ToolSpec {
            name: "apply_patch".into(),
            kind: "custom".into(),
            schema: Value::Null,
        }];
        match decide(&cfg(Scenario::WriteFile), &tools, false) {
            Reply::CustomToolCall { input, .. } => {
                assert!(input.contains("*** Add File: ola.txt"));
                assert!(input.contains("+olá do IA_SH_2"));
            }
            other => panic!("esperava CustomToolCall, veio {other:?}"),
        }
    }

    #[test]
    fn codex_sem_patch_usa_exec_command_com_escalonamento() {
        let tools = [
            tool("write_stdin", &["session_id", "chars"]),
            tool(
                "exec_command",
                &["cmd", "sandbox_permissions", "justification"],
            ),
        ];
        match decide(&cfg(Scenario::WriteFile), &tools, false) {
            Reply::ToolCall { name, arguments } => {
                assert_eq!(name, "exec_command");
                assert_eq!(arguments["sandbox_permissions"], "require_escalated");
                let cmd = arguments["cmd"].as_str().unwrap();
                assert!(cmd.contains("WriteAllText") && cmd.contains(FILE_NAME));
            }
            other => panic!("esperava exec_command, veio {other:?}"),
        }
    }

    #[test]
    fn depois_do_resultado_conclui() {
        assert_eq!(
            decide(
                &cfg(Scenario::WriteFile),
                &[tool("write", &["filePath"])],
                true
            ),
            Reply::Text(FINAL_REPLY.into())
        );
    }

    #[test]
    fn detecta_resultado_de_ferramenta_nos_tres_formatos() {
        let chat = json!({ "messages": [{ "role": "tool", "content": "ok" }] });
        let anthropic = json!({ "messages": [{ "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": "t", "content": "ok" }] }] });
        let responses = json!({ "input": [{ "type": "function_call_output", "call_id": "c", "output": "ok" }] });
        assert!(after_tool_result(Wire::Chat, &chat));
        assert!(after_tool_result(Wire::Anthropic, &anthropic));
        assert!(after_tool_result(Wire::Responses, &responses));
        assert!(!after_tool_result(
            Wire::Responses,
            &json!({ "input": [{ "type": "message" }] })
        ));
    }

    #[test]
    fn le_ferramentas_dos_tres_formatos() {
        let chat = json!({ "tools": [{ "type": "function", "function": { "name": "a", "parameters": {} } }] });
        let anthropic = json!({ "tools": [{ "name": "b", "input_schema": {} }] });
        let responses = json!({ "tools": [{ "type": "custom", "name": "c" }] });
        assert_eq!(tools_of(Wire::Chat, &chat)[0].name, "a");
        assert_eq!(tools_of(Wire::Anthropic, &anthropic)[0].name, "b");
        assert_eq!(tools_of(Wire::Responses, &responses)[0].kind, "custom");
    }

    #[test]
    fn streams_terminam_corretamente() {
        let chat = chat_stream(&Reply::Text("oi".into()), true);
        assert_eq!(chat.last().unwrap(), "[DONE]");
        let anth = anthropic_stream(
            &Reply::ToolCall {
                name: "Write".into(),
                arguments: json!({"a": 1}),
            },
            "m",
        );
        assert_eq!(anth.last().unwrap().0, "message_stop");
        assert!(
            anth.iter()
                .any(|(_, d)| d["delta"]["stop_reason"] == "tool_use")
        );
        let resp = responses_stream(&Reply::CustomToolCall {
            name: "apply_patch".into(),
            input: "x".into(),
        });
        assert_eq!(resp.last().unwrap()["type"], "response.completed");
        assert_eq!(
            resp.last().unwrap()["response"]["output"][0]["type"],
            "custom_tool_call"
        );
    }

    #[test]
    fn peso_por_formato() {
        let anth = json!({ "system": [{ "type": "text", "text": "abcd" }], "messages": [{}], "tools": [{ "name": "x" }] });
        let w = weigh(Wire::Anthropic, &anth);
        assert_eq!((w.system_chars, w.tool_count, w.message_count), (4, 1, 1));
        let resp = json!({ "instructions": "abcdefgh", "input": [{}, {}], "tools": [] });
        let w = weigh(Wire::Responses, &resp);
        assert_eq!((w.system_chars, w.tool_count, w.message_count), (8, 0, 2));
    }

    #[tokio::test]
    async fn rota_desconhecida_e_gravada() {
        let server = start(cfg(Scenario::Text)).await.unwrap();
        let addr = server.addr;
        tokio::task::spawn_blocking(move || {
            use std::io::{Read, Write};
            let mut s = std::net::TcpStream::connect(addr).unwrap();
            write!(
                s,
                "GET /api/oauth/profile HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            assert!(out.starts_with("HTTP/1.1 404"));
        })
        .await
        .unwrap();
        let rec = server.recorded();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].path, "/api/oauth/profile");
    }
}

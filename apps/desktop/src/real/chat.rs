//! Modo chat: histórico lido do banco das conversas, resposta em streaming pelo edge.

use std::sync::Arc;

use app_core::arbiter::Mode;
use edge_client::{ChatEvent as Wire, ChatMessage, ChatRequest as WireRequest};
use futures::StreamExt;
use tokio::sync::Notify;

use super::sink::emit;
use super::{Finish, Inner};
use crate::backend::{
    ChatEvent, ChatRequest, Effort, EventSink, HistoryMessage, HistoryRole, RunMode,
};

/// Estimativa grosseira de tokens (português: cerca de 3 caracteres por token).
fn estimate_tokens(text: &str) -> u32 {
    (text.chars().count() as u32 / 3).saturating_add(4)
}

/// Monta as mensagens do pedido: o histórico mais recente que cabe na janela de contexto
/// (70 %, com folga para a resposta) e, sempre, a mensagem nova. Sem janela conhecida, tudo.
pub fn fit_history(
    history: &[HistoryMessage],
    text: &str,
    context_length: Option<u32>,
) -> Vec<ChatMessage> {
    let mut kept: Vec<&HistoryMessage> = Vec::new();
    if let Some(context) = context_length {
        let mut budget = (context / 10 * 7)
            .saturating_sub(1024)
            .saturating_sub(estimate_tokens(text));
        for message in history.iter().rev() {
            let cost = estimate_tokens(&message.content);
            if cost > budget {
                break;
            }
            budget -= cost;
            kept.push(message);
        }
        kept.reverse();
    } else {
        kept.extend(history);
    }
    // Os modelos esperam começar por uma fala do usuário.
    while kept.first().is_some_and(|m| m.role != HistoryRole::User) {
        kept.remove(0);
    }
    let mut messages: Vec<ChatMessage> = kept
        .into_iter()
        .map(|m| ChatMessage {
            role: match m.role {
                HistoryRole::User => "user",
                HistoryRole::Assistant => "assistant",
            }
            .into(),
            content: m.content.clone(),
        })
        .collect();
    messages.push(ChatMessage {
        role: "user".into(),
        content: text.to_owned(),
    });
    messages
}

pub(super) fn effort_label(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
    }
}

pub(super) async fn run(
    inner: &Arc<Inner>,
    req: &ChatRequest,
    prior: &[HistoryMessage],
    sink: &EventSink,
    cancel: &Notify,
) -> Result<Finish, String> {
    debug_assert_eq!(req.mode, RunMode::Chat);
    if req.model.trim().is_empty() {
        return Err("Escolha um modelo antes de enviar.".into());
    }
    if !inner.roles.role_of(&req.model).allows_chat() {
        return Err(format!(
            "O modelo \"{}\" é só para o modo agente; escolha outro para o chat.",
            req.model
        ));
    }
    inner.ensure_online().await?;
    let client = inner.env.client().map_err(|e| e.to_string())?;
    let known = inner.model_info(&req.model);
    let messages = fit_history(
        prior,
        &req.text,
        known.as_ref().and_then(|m| m.context_length),
    );
    let wire = WireRequest {
        model: req.model.clone(),
        messages,
        reasoning_effort: known
            .as_ref()
            .is_some_and(|m| m.capabilities.reasoning)
            .then(|| effort_label(req.effort).to_owned()),
        ..Default::default()
    };

    let label = format!("chat {}", req.conversation_id);
    let Some(lease) = inner.lease(Mode::Chat, &label, sink, cancel).await? else {
        return Ok(Finish::Cancelled);
    };
    emit(sink, ChatEvent::Started)?;

    let mut stream = client.chat_stream(wire);
    let outcome = loop {
        let next = tokio::select! {
            biased;
            _ = cancel.notified() => break Finish::Cancelled,
            next = stream.next() => next,
        };
        match next {
            Some(Ok(Wire::Content(text))) => emit(sink, ChatEvent::Delta { text })?,
            Some(Ok(Wire::Reasoning(text))) => emit(sink, ChatEvent::Reasoning { text })?,
            Some(Ok(Wire::Usage {
                prompt_tokens,
                completion_tokens,
            })) => emit(
                sink,
                ChatEvent::Usage {
                    prompt_tokens,
                    completion_tokens,
                },
            )?,
            Some(Ok(Wire::Done { finish_reason })) => {
                if finish_reason.as_deref() == Some("length") {
                    emit(
                        sink,
                        ChatEvent::Notice {
                            message: "A resposta foi cortada pelo limite de tamanho.".into(),
                        },
                    )?;
                }
                break Finish::Completed;
            }
            Some(Err(e)) => return Err(e.to_string()),
            None => break Finish::Completed,
        }
    };
    // Soltar o stream cancela a requisição no servidor; só então a vaga é devolvida.
    drop(stream);
    drop(lease);
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: HistoryRole, content: &str) -> HistoryMessage {
        HistoryMessage {
            role,
            content: content.into(),
        }
    }

    #[test]
    fn keeps_everything_without_a_known_window() {
        let history = vec![
            msg(HistoryRole::User, "a"),
            msg(HistoryRole::Assistant, "b"),
        ];
        let out = fit_history(&history, "c", None);
        let roles: Vec<_> = out.iter().map(|m| m.role.as_str()).collect();
        assert_eq!(roles, ["user", "assistant", "user"]);
        assert_eq!(out.last().unwrap().content, "c");
    }

    #[test]
    fn drops_the_oldest_messages_and_starts_on_a_user_turn() {
        let big = "x".repeat(3000); // ~1000 tokens
        let history = vec![
            msg(HistoryRole::User, &big),
            msg(HistoryRole::Assistant, &big),
            msg(HistoryRole::User, "recente"),
            msg(HistoryRole::Assistant, "resposta recente"),
        ];
        // janela de 2600 tokens: 70 % = 1820, menos 1024 de folga = ~800 para o histórico
        let out = fit_history(&history, "agora", Some(2600));
        let contents: Vec<_> = out.iter().map(|m| m.content.as_str()).collect();
        assert_eq!(contents, ["recente", "resposta recente", "agora"]);
        // se o corte deixar uma fala do assistente na frente, ela também sai
        let history = vec![
            msg(HistoryRole::User, &big),
            msg(HistoryRole::Assistant, "curta"),
        ];
        let out = fit_history(&history, "agora", Some(2000));
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn the_new_message_always_goes() {
        let out = fit_history(&[], &"y".repeat(100_000), Some(100));
        assert_eq!(out.len(), 1);
    }
}

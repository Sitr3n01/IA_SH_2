//! Backend de demonstração: dados parecidos com os do protótipo, sem rede,
//! sem GPU e sem gravar nada em disco.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;

use crate::backend::{
    Backend, ChatEvent, ChatRequest, DoneReason, Effort, EventSink, Holder, MemoryGrantAnswer,
    MemoryGrantRequest, MemoryScope, ModeState, ModelInfo, PermissionAnswer, PermissionRequest,
    RunMode, SendShortcut, Settings,
};

const CHAT_ANSWER: &str = "Esta é uma resposta de demonstração, enviada em pedaços como o servidor local faria. Na aplicação, o modelo escolhido responde aqui.";
const AGENT_ANSWER: &str = "Vou conferir a organização do projeto e validar os testes. Antes de executar um comando, peço a sua permissão.";

/// Backend de demonstração, com estado só em memória.
pub struct DemoBackend {
    settings: Mutex<Settings>,
    cancelled: Mutex<HashSet<String>>,
}

impl DemoBackend {
    /// Cria o backend com as configurações padrão.
    pub fn new() -> Self {
        Self {
            settings: Mutex::new(Settings {
                nickname: "Usuário".into(),
                full_name: String::new(),
                send_shortcut: SendShortcut::Enter,
                reduce_motion: false,
                model: "qwen-3.8".into(),
                agent_model: "qwen-3.8".into(),
                engine: "opencode".into(),
                effort: Effort::Medium,
                agent_workdir: String::new(),
                claude_load_user_config: true,
            }),
            cancelled: Mutex::new(HashSet::new()),
        }
    }

    fn take_cancelled(&self, run_id: &str) -> bool {
        self.cancelled
            .lock()
            .is_ok_and(|mut set| set.remove(run_id))
    }
}

impl Default for DemoBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Backend for DemoBackend {
    async fn settings_get(&self) -> Result<Settings, String> {
        Ok(self.settings.lock().map_err(|e| e.to_string())?.clone())
    }

    async fn settings_save(&self, settings: Settings) -> Result<Settings, String> {
        *self.settings.lock().map_err(|e| e.to_string())? = settings.clone();
        Ok(settings)
    }

    async fn models_list(&self) -> Result<Vec<ModelInfo>, String> {
        Ok(vec![
            ModelInfo {
                id: "qwen-3.8".into(),
                name: "Qwen 3.8".into(),
                description: "Modelo local".into(),
                agent_capable: true,
                role: "both".into(),
            },
            ModelInfo {
                id: "inkling-2-mini".into(),
                name: "Inkling 2 Mini".into(),
                description: "Modelo local".into(),
                agent_capable: false,
                role: "chat".into(),
            },
        ])
    }

    async fn chat_send(&self, req: ChatRequest, sink: EventSink) -> Result<(), String> {
        let agent = req.mode == RunMode::Agent;
        sink(ChatEvent::Started)?;
        for word in (if agent { AGENT_ANSWER } else { CHAT_ANSWER }).split(' ') {
            if self.take_cancelled(&req.run_id) {
                return sink(ChatEvent::Done {
                    reason: DoneReason::Cancelled,
                });
            }
            tokio::time::sleep(Duration::from_millis(35)).await;
            sink(ChatEvent::Delta {
                text: format!("{word} "),
            })?;
        }
        if agent {
            sink(ChatEvent::PermissionRequest(PermissionRequest {
                id: "demo-permission".into(),
                title: "Posso executar este comando?".into(),
                command: "cargo test --workspace".into(),
                description: "Executa os testes do projeto. O resultado aparece nesta conversa."
                    .into(),
                who: "Agente · no projeto IA_SH_2".into(),
            }))?;
        } else if req.text.to_lowercase().contains("memória") {
            sink(ChatEvent::MemoryGrantRequest(MemoryGrantRequest {
                id: "demo-memory".into(),
                scopes: vec![MemoryScope::Profile, MemoryScope::Projects],
                reason: "O modelo pediu contexto sobre você para responder melhor.".into(),
            }))?;
        }
        sink(ChatEvent::Done {
            reason: DoneReason::Completed,
        })
    }

    async fn chat_cancel(&self, run_id: String) -> Result<(), String> {
        self.cancelled
            .lock()
            .map_err(|e| e.to_string())?
            .insert(run_id);
        Ok(())
    }

    async fn mode_state(&self) -> Result<ModeState, String> {
        Ok(ModeState {
            holder: Holder::Free,
            chat_available: true,
            agent_available: true,
            reason: None,
            queue_position: None,
            server_online: true,
        })
    }

    async fn permission_answer(&self, _answer: PermissionAnswer) -> Result<(), String> {
        Ok(())
    }

    async fn memory_grant_answer(&self, _answer: MemoryGrantAnswer) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn request(mode: RunMode, text: &str) -> ChatRequest {
        ChatRequest {
            run_id: "r1".into(),
            mode,
            conversation_id: "c1".into(),
            model: "qwen-3.8".into(),
            engine: None,
            effort: Effort::Low,
            text: text.into(),
            history: Vec::new(),
        }
    }

    fn collector() -> (EventSink, Arc<Mutex<Vec<ChatEvent>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = events.clone();
        let sink: EventSink = Arc::new(move |event| {
            sink_events.lock().unwrap().push(event);
            Ok(())
        });
        (sink, events)
    }

    #[tokio::test]
    async fn agent_run_asks_permission_then_finishes() {
        let backend = DemoBackend::new();
        let (sink, events) = collector();
        backend
            .chat_send(request(RunMode::Agent, "oi"), sink)
            .await
            .unwrap();
        let events = events.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, ChatEvent::PermissionRequest(_)))
        );
        assert!(matches!(
            events.last(),
            Some(ChatEvent::Done {
                reason: DoneReason::Completed
            })
        ));
    }

    #[tokio::test]
    async fn cancel_stops_the_stream() {
        let backend = DemoBackend::new();
        let (sink, events) = collector();
        backend.chat_cancel("r1".into()).await.unwrap();
        backend
            .chat_send(request(RunMode::Chat, "oi"), sink)
            .await
            .unwrap();
        assert!(matches!(
            events.lock().unwrap().last(),
            Some(ChatEvent::Done {
                reason: DoneReason::Cancelled
            })
        ));
    }
}

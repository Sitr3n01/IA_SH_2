//! O destino dos eventos da rodada em andamento, compartilhado com quem pergunta ao usuário
//! no meio dela (permissões do agente e pedidos de memória).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::backend::{ChatEvent, EventSink};

/// Manda um evento à interface; o erro vira texto e encerra a rodada.
pub fn emit(sink: &EventSink, event: ChatEvent) -> Result<(), String> {
    sink(event).map_err(|_| "A janela deixou de acompanhar esta resposta.".to_owned())
}

/// Id novo e único no processo para pedidos que a interface responde (`perm-3`).
pub fn next_id(prefix: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    format!("{prefix}-{}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

/// Canal da rodada de agente em curso (no máximo uma: o árbitro só dá uma vaga).
#[derive(Default)]
pub struct ActiveSink(Mutex<Option<EventSink>>);

impl ActiveSink {
    pub fn set(&self, sink: EventSink) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(sink);
    }

    pub fn clear(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// `true` se havia uma rodada ativa e a interface recebeu o evento.
    pub fn emit(&self, event: ChatEvent) -> bool {
        let sink = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        sink.is_some_and(|sink| sink(event).is_ok())
    }
}

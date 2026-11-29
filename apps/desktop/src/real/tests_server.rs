//! Painel do servidor e métricas do agente contra o `mock-llm`: o monitor, a reserva pelo edge, o
//! servidor parado e a telemetria lida durante um turno. Nada de servidor real.

use std::time::Duration;

use engines::EngineKind;
use mock_llm::Scenario;
use serde_json::json;

use super::tests::{Events, Harness, agent_request, engine_available, harness, work_dir};
use crate::backend::{Backend, ChatEvent, DoneReason};

/// Porta que ninguém escuta (o serviço "discard" não roda no Windows).
const CLOSED: &str = "http://127.0.0.1:9";

fn point(h: &Harness, monitor: &str, status: Option<&str>) {
    let env = &h.backend.inner().env;
    let mut settings = env.settings();
    settings.monitor_url = Some(monitor.into());
    if let Some(status) = status {
        settings.edge_status_url = Some(status.into());
    }
    env.set_settings(settings);
}

#[tokio::test]
async fn the_panel_reads_the_monitor_then_the_edge_then_reports_the_server_down() {
    let h = harness(Scenario::Text, None).await;

    // 1. Com o monitor: a máquina, a fase e os veredictos vêm do snapshot.
    point(&h, &h.mock.root_url(), None);
    h.mock.set_monitor_snapshot(Some(json!({
        "edge": { "reachable": true,
                  "status": { "active_model": "mock-agent", "gate": { "active": 1, "queued": 0 },
                              "capacity": { "model": "mock-agent" },
                              "model_statuses": [{ "id": "mock-agent", "available": true, "active": true,
                                                   "process_state": "running", "loaded_tier": "64k" }] },
                  "inference": { "live": [{ "model": "mock-agent", "phase": "generating",
                                            "tokens_per_second": 27.0, "output_tokens": 10 }] } },
        "activity": { "phase": "generating" },
        "hardware": { "vram_total_mib": 16304.0, "vram_dedicated_mib": 9000.0, "cpu_util": 9.0 }
    })));
    let view = h.backend.server_snapshot().await.unwrap();
    assert!(view.online && view.monitor);
    assert_eq!(view.phase, "generating");
    assert_eq!(view.loaded_tier.as_deref(), Some("64k"));
    assert_eq!(view.live.unwrap().tokens_per_second, Some(27.0));
    assert_eq!(view.hardware.unwrap().vram_used_mib, Some(9000.0));
    // o nome vem do que o app já listou (o status do monitor não trouxe `models`)
    assert_eq!(view.models[0].id, "mock-agent");
    assert!(!view.models[0].name.is_empty());
    // a página completa recebe o snapshot como veio e os endereços das configurações
    let detail = h.backend.server_detail().await.unwrap();
    assert_eq!(
        detail.snapshot.as_ref().unwrap()["activity"]["phase"],
        "generating"
    );
    assert!(detail.status.is_none() && detail.inference.is_none());
    let root = h.mock.root_url();
    let root = root.trim_end_matches('/');
    assert_eq!(detail.endpoints.openai, format!("{root}/v1"));
    assert_eq!(detail.endpoints.anthropic, root);
    assert_eq!(detail.endpoints.control, root);
    assert_eq!(detail.endpoints.monitor, root);

    // 2. Sem o monitor (404): o status e a telemetria do próprio edge.
    h.mock.set_monitor_snapshot(None);
    h.mock.set_inference(Some(json!({
        "live": [],
        "recent": [{ "model": "mock-agent", "started_at": "t1", "prompt_tokens": 1200,
                     "output_tokens": 80, "decode_tokens_per_second": 31.0 }]
    })));
    let view = h.backend.server_snapshot().await.unwrap();
    assert!(view.online && !view.monitor, "{view:?}");
    assert_eq!(view.phase, "idle");
    let last = view.last_request.unwrap();
    assert_eq!(
        (last.prompt_tokens, last.tokens_per_second),
        (Some(1200), Some(31.0))
    );
    let detail = h.backend.server_detail().await.unwrap();
    assert!(detail.snapshot.is_none());
    assert_eq!(detail.status.unwrap()["service"], "cia-edge");
    assert_eq!(
        detail.inference.unwrap().recent[0].prompt_tokens,
        Some(1200)
    );

    // 3. Nada responde: servidor desligado, sem erro para a interface.
    point(&h, CLOSED, Some(CLOSED));
    let view = h.backend.server_snapshot().await.unwrap();
    assert!(!view.online && !view.monitor);
    assert_eq!(view.phase, "offline");
}

/// Um turno de agente manda a janela no começo, a velocidade da requisição em andamento e, ao
/// terminar uma requisição nova, o contexto dela (prompt + saída).
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_turn_reports_window_speed_and_context_from_the_edge() {
    let kind = EngineKind::OpenCode;
    if !engine_available(kind) {
        return;
    }
    let work = work_dir();
    let h = harness(Scenario::Text, Some(work.path())).await;
    // a requisição antiga é de antes do turno e não conta
    h.mock.set_inference(Some(json!({
        "live": [], "recent": [{ "model": "mock-agent", "started_at": "antes", "prompt_tokens": 1 }]
    })));
    let events = Events::default();
    let backend = h.backend.clone();
    let sink = events.sink();
    let run = tokio::spawn(async move {
        backend
            .chat_send(agent_request("r1", kind, "diga olá"), sink)
            .await
    });
    events
        .wait_for("a janela do agente", |all| {
            all.iter().any(|e| {
                matches!(
                    e,
                    ChatEvent::Metrics {
                        window: Some(_),
                        ..
                    }
                )
            })
        })
        .await;
    // a leitura de base já foi feita: agora termina uma requisição nova do motor
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.mock.set_inference(Some(json!({
        "live": [{ "model": "mock-agent", "phase": "generating", "tokens_per_second": 33.5 }],
        "recent": [{ "model": "mock-agent", "started_at": "agora", "prompt_tokens": 7000,
                     "output_tokens": 120, "decode_tokens_per_second": 30.0 }]
    })));
    run.await.unwrap().unwrap();
    assert_eq!(
        events.done(),
        Some(DoneReason::Completed),
        "{:?}",
        events.all()
    );
    let metrics: Vec<_> = events
        .all()
        .into_iter()
        .filter_map(|e| match e {
            ChatEvent::Metrics {
                tokens_per_second,
                context_tokens,
                window,
            } => Some((tokens_per_second, context_tokens, window)),
            _ => None,
        })
        .collect();
    assert!(
        metrics.iter().any(|m| m.2.is_some_and(|w| w > 0)),
        "{metrics:?}"
    );
    assert!(
        metrics
            .iter()
            .any(|m| m.0 == Some(33.5) && m.1 == Some(7120)),
        "a velocidade e o contexto chegam juntos: {metrics:?}"
    );
    assert_eq!(
        metrics.iter().filter(|m| m.1.is_some()).count(),
        1,
        "a mesma requisição só conta uma vez: {metrics:?}"
    );
}

//! Testes do cliente do edge contra o mock-llm.

use std::time::Duration;

use edge_client::{ChatEvent, ChatMessage, ChatRequest, EdgeClient, EdgeError};
use futures::StreamExt;
use mock_llm::{ChatScript, MockBusy, MockConfig, MockModel, MockServer, Rejection, Scenario};

async fn server() -> MockServer {
    mock_llm::start(MockConfig {
        workspace: std::env::temp_dir(),
        scenario: Scenario::Text,
    })
    .await
    .unwrap()
}

fn client(s: &MockServer) -> EdgeClient {
    EdgeClient::new(&s.root_url(), Some("segredo".into()))
        .unwrap()
        .with_status_url(&s.root_url())
        .unwrap()
}

fn request() -> ChatRequest {
    ChatRequest {
        model: "mock-agent".into(),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: "oi".into(),
        }],
        ..Default::default()
    }
}

#[tokio::test]
async fn modelos_com_e_sem_context_length() {
    let s = server().await;
    let c = client(&s);
    let m = c.list_models().await.unwrap();
    assert_eq!(m[0].id, "mock-agent");
    assert_eq!(m[0].context_length, None);

    s.set_models(vec![MockModel {
        id: "qwen".into(),
        context_length: Some(65536),
    }]);
    let m = c.list_models().await.unwrap();
    assert_eq!(m[0].context_length, Some(65536));
    assert_eq!(m[0].owned_by.as_deref(), Some("mock"));
    assert!(!m[0].capabilities.function_calling);

    let auth = s
        .recorded()
        .iter()
        .flat_map(|r| r.headers.clone())
        .find(|(k, _)| k == "authorization")
        .unwrap();
    assert_eq!(auth.1, "Bearer segredo");
}

#[tokio::test]
async fn stream_com_raciocinio_texto_uso_e_fim() {
    let s = server().await;
    s.set_chat_script(ChatScript {
        reasoning: vec!["pen".into(), "sando".into()],
        content: vec!["Ol".into(), "á".into()],
        prompt_tokens: 7,
        completion_tokens: 3,
    });
    let events: Vec<_> = client(&s)
        .chat_stream(request())
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        events,
        vec![
            ChatEvent::Reasoning("pen".into()),
            ChatEvent::Reasoning("sando".into()),
            ChatEvent::Content("Ol".into()),
            ChatEvent::Content("á".into()),
            ChatEvent::Usage {
                prompt_tokens: 7,
                completion_tokens: 3
            },
            ChatEvent::Done {
                finish_reason: Some("stop".into())
            },
        ]
    );
    let recorded = s.recorded();
    let body = &recorded.last().unwrap().body;
    assert_eq!(body["stream"], true);
    assert_eq!(body["stream_options"]["include_usage"], true);
}

#[tokio::test]
async fn stream_padrao_do_mock() {
    let s = server().await;
    let events: Vec<_> = client(&s).chat_stream(request()).collect().await;
    assert!(matches!(events.last().unwrap(), Ok(ChatEvent::Done { .. })));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Ok(ChatEvent::Content(_))))
    );
}

#[tokio::test]
async fn soltar_o_stream_cancela_a_requisicao() {
    let s = server().await;
    s.set_token_delay(Duration::from_millis(100));
    s.set_chat_script(ChatScript {
        reasoning: vec![],
        content: (0..200).map(|i| format!("t{i} ")).collect(),
        prompt_tokens: 1,
        completion_tokens: 200,
    });
    let mut stream = Box::pin(client(&s).chat_stream(request()));
    assert!(matches!(
        stream.next().await.unwrap().unwrap(),
        ChatEvent::Content(_)
    ));
    drop(stream);
    for _ in 0..50 {
        if s.stream_disconnects() == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("o mock não viu a desconexão");
}

#[tokio::test]
async fn toda_requisicao_leva_o_rotulo_do_cliente() {
    let s = server().await;
    let c = client(&s);
    c.list_models().await.unwrap();
    c.status().await.unwrap();
    let _ = c.chat_stream(request()).collect::<Vec<_>>().await;
    let recorded = s.recorded();
    assert!(recorded.len() >= 2, "{recorded:?}");
    for r in recorded {
        let label = r.headers.iter().find(|(k, _)| k == "x-cia-client");
        assert_eq!(label.map(|(_, v)| v.as_str()), Some("ia-sh-2"), "{r:?}");
    }
}

#[tokio::test]
async fn http_429_traz_retry_after() {
    let s = server().await;
    s.set_chat_rejection(Some(Rejection {
        status: 429,
        retry_after_s: Some(7),
    }));
    let first = client(&s).chat_stream(request()).next().await.unwrap();
    let err = first.unwrap_err();
    assert!(matches!(
        err,
        EdgeError::Busy {
            retry_after_s: Some(7)
        }
    ));
    assert_eq!(
        err.to_string(),
        "O servidor local está ocupado. Tente de novo em 7 s."
    );
}

#[tokio::test]
async fn erros_de_credencial_e_servidor() {
    let s = server().await;
    let c = client(&s);
    s.set_chat_rejection(Some(Rejection {
        status: 401,
        retry_after_s: None,
    }));
    assert!(matches!(
        c.chat_stream(request()).next().await.unwrap(),
        Err(EdgeError::Credential)
    ));
    s.set_chat_rejection(Some(Rejection {
        status: 503,
        retry_after_s: None,
    }));
    let err = c.chat_stream(request()).next().await.unwrap().unwrap_err();
    assert!(
        matches!(&err, EdgeError::Server { status: 503, body } if body.contains("ocupado")),
        "{err}"
    );
}

#[tokio::test]
async fn conexao_recusada() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let c = EdgeClient::new(&format!("http://127.0.0.1:{port}"), None).unwrap();
    let err = c.list_models().await.unwrap_err();
    assert!(matches!(err, EdgeError::NotRunning));
    assert_eq!(err.to_string(), "O servidor local não está rodando.");
    let err = c.chat_stream(request()).next().await.unwrap().unwrap_err();
    assert!(matches!(err, EdgeError::NotRunning));
}

#[tokio::test]
async fn status_livre_e_ocupado() {
    let s = server().await;
    let c = client(&s);
    let st = c.status().await.unwrap();
    assert!(st.ready);
    assert_eq!(st.busy_reason(), None);

    s.set_busy(Some(MockBusy {
        active_client: "Claude Local".into(),
        active_model: "qwen".into(),
        waiting: 1,
        oldest_wait_seconds: 5.0,
    }));
    let st = c.status().await.unwrap();
    assert_eq!(st.active_model.as_deref(), Some("qwen"));
    assert_eq!(st.gate.active_client.as_deref(), Some("Claude Local"));
    assert_eq!(st.raw["service"], "cia-edge");
    assert_eq!(
        st.busy_reason().unwrap(),
        "O servidor local está ocupado com Claude Local (modelo qwen), com 1 na fila (o mais antigo espera 5 s)."
    );
}

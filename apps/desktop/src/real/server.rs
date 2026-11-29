//! O painel do servidor e as métricas do agente: a leitura vem só do plano de controle e do
//! monitor, sem chave de inferência e sem pedir nada ao modelo. As ações (carregar, trocar,
//! iniciar, Claude Desktop) passam por [`ServerControl`](crate::server_control::ServerControl).

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use edge_client::{EdgeClient, Inference, MonitorClient};

use super::{Inner, lock};
use crate::server_control::{ClaudeView, Installation, ServerAction};
use crate::server_view::{self, Endpoints, ServerDetail, ServerView};

/// O retrato do Claude Desktop sai de um processo da bandeja, que ainda testa o gateway: vale
/// por um tempo.
const CLAUDE_CACHE: Duration = Duration::from_secs(120);

/// Solta a vez das ações do servidor ao sair, até num erro.
struct Turn<'a>(&'a std::sync::atomic::AtomicBool);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// O que o painel leu: o snapshot do monitor ou, sem ele, o status e a telemetria do edge.
#[derive(Default)]
struct Fetched {
    snapshot: Option<serde_json::Value>,
    status: Option<serde_json::Value>,
    inference: Option<Inference>,
}

impl Inner {
    /// Cliente só do plano de controle (status e telemetria): não lê a chave de inferência.
    pub(crate) fn control_client(&self) -> Option<EdgeClient> {
        let settings = self.env.settings();
        let client = EdgeClient::new(&settings.edge_base_url, None).ok()?;
        match settings.edge_status_url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => client.with_status_url(url).ok(),
            _ => Some(client),
        }
    }

    fn monitor_client(&self) -> Option<MonitorClient> {
        let settings = self.env.settings();
        match settings.monitor_url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => MonitorClient::new(url).ok(),
            _ => MonitorClient::for_edge(&settings.edge_base_url).ok(),
        }
    }

    /// O monitor primeiro (traz a máquina); sem ele, o status e a telemetria do edge.
    async fn fetch_server(&self) -> Fetched {
        if let Some(monitor) = self.monitor_client()
            && let Ok(snapshot) = monitor.snapshot().await
        {
            return Fetched {
                snapshot: Some(snapshot),
                ..Fetched::default()
            };
        }
        let Some(client) = self.control_client() else {
            return Fetched::default();
        };
        let (status, inference) = tokio::join!(client.status(), client.inference());
        Fetched {
            snapshot: None,
            status: status.ok().map(|s| s.raw),
            inference: inference.ok(),
        }
    }

    fn build_view(&self, fetched: &Fetched) -> ServerView {
        let names = |id: &str| self.model_info(id).and_then(|m| m.display_name);
        let mut view = server_view::build(
            fetched.snapshot.as_ref(),
            fetched.status.as_ref(),
            fetched.inference.clone(),
            &names,
        );
        // sem o ambiente no status, a porta do plano de controle diz qual é (como na bandeja)
        if let Some(health) = view.health.as_mut()
            && health.environment.is_none()
        {
            health.environment = Installation::for_control_url(&self.control_url())
                .map(|i| i.environment().to_owned());
        }
        view
    }

    /// O plano de controle das configurações (o mesmo que o painel lê).
    fn control_url(&self) -> String {
        self.control_client()
            .as_ref()
            .map(EdgeClient::control_url)
            .unwrap_or_default()
    }

    /// Uma ação no servidor. Carregar, trocar, descarregar e encerrar tiram a vaga de quem estiver
    /// usando: com o app respondendo, a interface pede para esperar. Uma ação por vez.
    pub(crate) async fn server_action(&self, action: ServerAction) -> Result<(), String> {
        if action.interrupts_inference() {
            let state = self.arbiter.snapshot();
            if state.active.is_some() || !state.queue.is_empty() {
                return Err("Espere a resposta do app terminar: esta ação tira o modelo de quem está usando.".into());
            }
        }
        if self.server_busy.swap(true, Ordering::SeqCst) {
            return Err("Outra ação do servidor ainda está em andamento.".into());
        }
        let _turn = Turn(&self.server_busy);
        let url = self.control_url();
        let result = self.control.run(&url, &action).await;
        // o estado mudou: o árbitro e o retrato do Claude leem de novo
        *lock(&self.probe_cache) = None;
        if action.is_claude() {
            *lock(&self.claude_cache) = None;
        }
        result
    }

    /// O Claude Desktop como a bandeja o vê, guardado por [`CLAUDE_CACHE`].
    pub(crate) async fn server_claude(&self) -> ClaudeView {
        if let Some((at, view)) = lock(&self.claude_cache).clone()
            && at.elapsed() < CLAUDE_CACHE
        {
            return view;
        }
        let view = self.control.claude(&self.control_url()).await;
        *lock(&self.claude_cache) = Some((Instant::now(), view.clone()));
        view
    }

    /// O painel lateral.
    pub(crate) async fn server_view(&self) -> ServerView {
        let fetched = self.fetch_server().await;
        self.build_view(&fetched)
    }

    /// A página completa: o painel, os dados como vieram e os endereços.
    pub(crate) async fn server_detail(&self) -> ServerDetail {
        let fetched = self.fetch_server().await;
        let view = self.build_view(&fetched);
        let endpoints = self.endpoints();
        ServerDetail {
            view,
            snapshot: fetched.snapshot,
            status: fetched.status,
            inference: fetched.inference,
            endpoints,
        }
    }

    fn endpoints(&self) -> Endpoints {
        let control = self.control_client();
        let api = control
            .as_ref()
            .map(EdgeClient::api_url)
            .unwrap_or_default();
        Endpoints {
            openai: if api.is_empty() {
                api.clone()
            } else {
                format!("{api}/v1")
            },
            anthropic: api,
            control: control
                .as_ref()
                .map(EdgeClient::control_url)
                .unwrap_or_default(),
            monitor: self
                .monitor_client()
                .map(|m| m.base_url().as_str().trim_end_matches('/').to_owned())
                .unwrap_or_default(),
        }
    }

    /// A telemetria do edge, para as métricas do agente.
    pub(crate) async fn inference(&self) -> Option<Inference> {
        self.control_client()?.inference().await.ok()
    }
}

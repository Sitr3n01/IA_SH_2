//! Leitura do painel do servidor e das métricas do agente: só o plano de controle e o monitor,
//! sem chave de inferência e sem pedir nada ao modelo.

use edge_client::{EdgeClient, Inference, MonitorClient};

use super::Inner;
use crate::server_view::{self, Endpoints, ServerDetail, ServerView};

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
        server_view::build(
            fetched.snapshot.as_ref(),
            fetched.status.as_ref(),
            fetched.inference.clone(),
            &names,
        )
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

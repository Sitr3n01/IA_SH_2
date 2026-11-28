//! Erros do cliente do edge, com mensagens em português.

/// Falha ao falar com o servidor local.
#[derive(Debug, thiserror::Error)]
pub enum EdgeError {
    /// Conexão recusada ou fora do ar.
    #[error("O servidor local não está rodando.")]
    NotRunning,
    /// 401 ou 403: a chave falta ou não vale.
    #[error("O servidor local recusou a credencial (chave ausente ou inválida).")]
    Credential,
    /// O Gerenciador de Credenciais do Windows falhou (o código é o do Windows; nunca o segredo).
    #[error("Não foi possível ler a credencial do Windows (erro {code}).")]
    CredentialStore { code: u32 },
    /// 429: a fila está cheia; `retry_after_s` vem do cabeçalho `Retry-After`.
    #[error("{}", busy_text(*.retry_after_s))]
    Busy { retry_after_s: Option<u64> },
    /// 5xx, com um trecho curto do corpo.
    #[error("Erro do servidor local ({status}): {body}")]
    Server { status: u16, body: String },
    /// Outro 4xx: o pedido foi recusado.
    #[error("O servidor local recusou o pedido ({status}): {body}")]
    Rejected { status: u16, body: String },
    /// Resposta que não segue o formato esperado.
    #[error("Resposta inesperada do servidor local: {0}")]
    Protocol(String),
    /// Qualquer outra falha de rede.
    #[error("Falha de rede ao falar com o servidor local: {0}")]
    Network(String),
}

/// Atalho para resultados do cliente.
pub type Result<T> = std::result::Result<T, EdgeError>;

fn busy_text(retry_after_s: Option<u64>) -> String {
    match retry_after_s {
        Some(s) => format!("O servidor local está ocupado. Tente de novo em {s} s."),
        None => "O servidor local está ocupado. Tente de novo em instantes.".into(),
    }
}

impl From<reqwest::Error> for EdgeError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_connect() {
            EdgeError::NotRunning
        } else {
            EdgeError::Network(e.without_url().to_string())
        }
    }
}

/// Trecho curto e legível do corpo de um erro (usa `error.message` quando houver).
pub(crate) fn excerpt(body: &str) -> String {
    let text = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .and_then(|m| m.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| body.trim().to_owned());
    let mut short: String = text.chars().take(200).collect();
    if text.chars().count() > 200 {
        short.push('…');
    }
    short
}

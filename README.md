# IA_SH_2

App central em Rust para usar modelos locais com:
- uma base pessoal local, que os agentes só leem com autorização;
- um modo chat;
- um modo agente que usa o motor de harnesses prontos via ACP (Agent Client Protocol): OpenCode, Claude Agent, Codex e Hermes Agent.

O app conversa com o servidor local de IA (edge em `http://127.0.0.1:18090`).

Estado atual: OpenCode, Claude Agent e Codex funcionam via ACP contra um LLM falso, sem GPU (spikes 01 e 02). Veja `docs/RESULTADOS-SPIKE-02.md`. A arquitetura está em `docs/ARQUITETURA.md`.

**Hermes desativado por enquanto (27/11):** ele trava no Windows ao executar uma escrita aprovada.
- A CLI recusa o motor, a sondagem o mostra como desativado e os testes dele são pulados.
- Para reativar, defina `IA_SH_ENABLE_HERMES=1`.

Regra de segurança: o app sempre abre a sessão no modo que pergunta ao usuário. Claude abre em `default` e Codex em `read-only`. Se o motor não oferecer o modo pedido, a rodada falha em vez de seguir num modo mais permissivo.

## Estrutura
| Caminho | O que é |
|---|---|
| `crates/engines` | Executor ACP genérico (com `session/set_mode`), lançamento isolado dos 4 motores (`launch.rs`), catálogo |
| `crates/mock-llm` | LLM falso com roteiro fixo, nos formatos OpenAI Chat, Anthropic Messages e OpenAI Responses |
| `apps/spike-acp` | CLI de teste e testes de ponta a ponta |
| `design/pergaminho` | Design system Pergaminho: `tokens.json` (fonte), `tokens.css` (gerado por `build_tokens.py`), guia (`README.md`), componentes (`components/*`), e o painel de exemplo (`preview/painel.html`) |
| `.tools/` | Adaptadores ACP em Node (fora do git; reinstale com o comando abaixo) |

## Pré-requisitos
- Rust 1.88 ou mais novo (testado com 1.99).
- OpenCode instalado (`opencode.exe` no PATH, no npm global ou em `IA_SH_OPENCODE`).
- Para os outros motores:
  ```powershell
  npm install --prefix .tools @agentclientprotocol/claude-agent-acp @agentclientprotocol/codex-acp
  ```
  O Hermes é lido de `%LOCALAPPDATA%\hermes\hermes-agent\venv\Scripts\hermes-acp.exe` ou de `IA_SH_HERMES_ACP`.

## Comandos
```powershell
cargo test --workspace
cargo run -p spike-acp -- --engine claude --scenario write --policy allow
cargo run -p spike-acp -- --engine codex --scenario write --policy reject --dump-requests codex.jsonl
cargo run -p spike-acp -- --probe all
```

Nada aqui usa a GPU nem o servidor local: os testes usam o `mock-llm`.

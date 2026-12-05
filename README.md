# IA_SH_2

App central em Rust para usar modelos locais com:
- uma base pessoal local, que os agentes só leem com autorização;
- um modo chat;
- um modo agente que usa o motor de harnesses prontos via ACP (Agent Client Protocol): OpenCode, Claude Agent, Codex e Hermes Agent.

O app conversa com o servidor local de IA (edge em `http://127.0.0.1:18090`).

Para agentes e colaboradores: leia [`AGENTS.md`](AGENTS.md) (regras, mapa do código e comandos) e pegue tarefas em [`docs/PROXIMOS-PASSOS.md`](docs/PROXIMOS-PASSOS.md).

Estado atual (28/11): fase 2 pronta contra um LLM falso, sem GPU. Já existem o árbitro de modos, as configurações, o cliente do servidor, a memória pessoal com concessões e a ponte MCP, a sessão de agente interativa (OpenCode, Claude Agent e Codex) e o app Tauri com o backend real. Veja `docs/RESULTADOS-FASE-2.md`. A arquitetura está em `docs/ARQUITETURA.md`.

**Hermes desativado por enquanto (27/11):** ele trava no Windows ao executar uma escrita aprovada.
- A CLI recusa o motor, a sondagem o mostra como desativado e os testes dele são pulados.
- Para reativar, defina `IA_SH_ENABLE_HERMES=1`.

Regra de segurança: o agente trabalha no modo de permissão que você escolhe ao lado da pasta (Perguntar, Aceitar edições, Planejar ou Controle total); o padrão é Perguntar, com o Claude em `default` e o Codex em `read-only`. Os agentes só leem a memória pessoal pela ponte com uma concessão sua, pedida a cada leitura, mas no Controle total o motor pode abrir o arquivo da memória direto. Se o motor não oferecer o modo pedido, a rodada falha em vez de seguir num modo mais permissivo.

## Estrutura
| Caminho | O que é |
|---|---|
| `crates/app-core` | Árbitro de modos (uma vaga, fila em ordem de chegada), configurações e papéis dos modelos |
| `crates/edge-client` | Cliente do servidor local: modelos, chat em streaming, status, credenciais do Windows |
| `crates/memory` | Memória pessoal (SQLite + FTS5), auditoria e o canal de concessões (named pipe) |
| `crates/engines` | Sessão ACP interativa (`session.rs`), lançamento isolado dos motores (`launch.rs`), skills e hooks do Claude (`claude_user.rs`), catálogo |
| `crates/mock-llm` | LLM falso com roteiro fixo, nos formatos OpenAI Chat, Anthropic Messages e OpenAI Responses |
| `apps/central-mcp` | Ponte MCP da memória, que pede concessão a cada chamada |
| `apps/desktop` | App Tauri 2 com a interface Ahri (`ui/`), o backend real (`src/real/`) e o de demonstração |
| `apps/spike-acp` | CLI de teste e testes de ponta a ponta dos motores |
| `design/ahri` | Guia da interface Ahri, o design definitivo aprovado em 28/11 (`README.md`, `PORTABILIDADE.md`, capturas em `evidencias/`) |
| `design/pergaminho` | Base de tokens e componentes da interface: `tokens.json` (fonte), `tokens.css` (gerado por `build_tokens.py`), guia (`README.md`), componentes (`components/*`), e o painel de exemplo (`preview/painel.html`) |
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
cargo build -p central-mcp        # os testes da ponte de memória usam o binário
cargo test --workspace
cargo run -p desktop                # o app; com IA_SH_DEMO=1 usa o backend de demonstração
cargo run -p spike-acp -- --engine claude --scenario write --policy allow
cargo run -p spike-acp -- --engine codex --scenario write --policy reject --dump-requests codex.jsonl
cargo run -p spike-acp -- --probe all
```

Nada aqui usa a GPU nem o servidor local: os testes usam o `mock-llm`.

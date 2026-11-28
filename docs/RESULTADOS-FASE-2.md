# Fase 2: núcleo, memória, chat, sessão de agente e app (28/11/2026)

Tudo foi testado contra o `mock-llm`. Nada usou a GPU nem o servidor que está rodando.

## O que existe agora

| Peça | Onde | O que faz |
|---|---|---|
| Árbitro de modos | `crates/app-core/src/arbiter.rs` | Concede uma vaga por vez. A fila é única, em ordem de chegada, para chat e agente. O servidor tem a palavra final: se outro app o estiver usando, nada é liberado. A vaga se devolve sozinha quando o pedido termina ou é cancelado. |
| Configurações | `crates/app-core/src/settings.rs` | Gravam em `%APPDATA%\IA_SH_2\settings.toml` de forma atômica. Um arquivo corrompido vira `.bak` e o app volta aos padrões, com um aviso. |
| Papéis dos modelos | `crates/app-core/src/roles.rs`, `apps/desktop/modelos.toml` | Cada modelo é chat, agente ou ambos. A primeira regra que casar vale. Um modelo sem regra só aparece no chat. Uma cópia em `%APPDATA%\IA_SH_2\modelos.toml` substitui a embutida. |
| Cliente do servidor | `crates/edge-client` | Lista modelos com `context_length`, faz chat em streaming (texto, raciocínio, uso de tokens) e lê o status da porta de controle. Toda requisição leva `X-CIA-Client: ia-sh-2`. As chaves vêm do Gerenciador de Credenciais do Windows: `CIA Local AI/inference` e `CIA Local AI/claude-gateway`. |
| Memória pessoal | `crates/memory` | SQLite com FTS5: perfil, projetos, memórias e auditoria. O banco fica em `%APPDATA%\IA_SH_2\memoria.db`. |
| Concessões | `crates/memory/src/broker.rs` | Named pipe local. Cada leitura de agente pede autorização, com token por sessão. As respostas possíveis são permitir uma vez, permitir na sessão ou negar. Erro, tempo esgotado ou token errado contam como negação. Toda decisão é auditada, e o token nunca entra na auditoria. |
| Ponte MCP | `apps/central-mcp` | Servidor MCP por stdio, com rmcp 3.12. Abre o banco só para leitura. Ferramentas: `perfil_ler`, `projetos_listar`, `memoria_buscar` e `memoria_ler`. |
| Sessão de agente | `crates/engines/src/session.rs` | Sessão ACP longa, com várias rodadas, permissão interativa, cancelamento, fechamento e servidores MCP anexados. Nunca aprova sozinha. Se a opção pedida não existir, a rodada é negada ou cancelada. |
| Claude com as suas skills e hooks (D2) | `crates/engines/src/claude_user.rs` | Usa uma pasta de configuração do próprio app. Copia `skills/` e mescla só a seção `hooks` do seu `settings.json`. Nunca lê credenciais, `env`, `apiKeyHelper` nem `permissions`. |
| App desktop | `apps/desktop` | Tauri 2, com a interface Pergaminho e o backend real. Com `IA_SH_DEMO=1`, roda o backend de demonstração. |

## Resultados por motor (mock)

| Teste | OpenCode | Claude | Codex |
|---|---|---|---|
| Várias rodadas na mesma sessão | passa | passa | passa |
| Permissão interativa (uma vez e depois negar) | passa | passa | passa (negar encerra a rodada como `Cancelled`) |
| Cancelar no meio de uma resposta lenta | passa | passa | passa |
| Ponte de memória: permitir e negar | passa | passa | passa |

O app completo, chamando o backend real, só foi testado com o OpenCode.

## Achados de segurança
- **Ferramentas MCP:** o OpenCode e o Codex não pedem permissão ao usuário para usá-las. Para eles, a concessão de memória é a única barreira, e ela bloqueia por padrão. O Claude pergunta.
- **Configuração de projeto no Claude:** o adaptador do Claude carrega `settingSources` de usuário, de projeto e local. Um projeto com regras de "permitir sempre" no próprio `.claude/` pode liberar ferramentas sem perguntar, como no Claude Code normal. O modo `default` continua sendo aplicado e falha fechado.
- **Seu `~/.claude` hoje:** não tem hooks, então só as 5 skills são importadas. `local` e `opencode` não funcionam dentro do app.
- **Pipe:** o named pipe usa as permissões padrão do Windows. Fica pendente restringir o acesso ao seu usuário; hoje quem protege é o token de sessão.
- **Codex e acentos:** o Codex embaralha os acentos nas descrições das ferramentas MCP. Os resultados das ferramentas chegam intactos.

## Números
- O executável de release tem 9,1 MB.
- O app usa uns 361 MB de RAM no total: o processo próprio fica em 35 MB, e o restante é do WebView2. A memória privada é de uns 183 MB.

## Pendências
- **Esforço:** o seletor ainda não chega aos motores de agente, porque `launch.rs` não tem onde recebê-lo.
- **`central-mcp.exe`:** precisa ir ao lado do executável do app. Sem ele, o agente roda sem memória e mostra um aviso.
- **Configurações:** falta um seletor de pasta para o diretório de trabalho e um interruptor para "Claude carrega skills e hooks".
- **Claude e Codex no app:** o caminho de agente deles pelo app completo ainda não foi testado. Pela sessão de motor, os dois passam.
- **Modelos reais:** os testes com modelo de verdade só acontecem com o seu OK para usar a GPU.

# Próximos passos do IA_SH_2 (backlog para agentes, 28/11/2026)

Leia antes o [`AGENTS.md`](../AGENTS.md), que tem as regras, o mapa do código e os comandos. O que já existe está em [`RESULTADOS-FASE-2.md`](RESULTADOS-FASE-2.md). O backlog do servidor e da campanha com GPU fica em `C:\IA\IA_local_server\docs\plans\PROXIMOS-PASSOS-20261128.md`.

## Estado em 28/11
- **Testes (fim do dia 28/11):** `cargo test --workspace` passa com 286 testes, 0 falhas. Fica 1 ignorado (o teste de escrita do Hermes), e os 2 testes do Hermes são pulados porque ele está desativado. Clippy e fmt estão limpos. Os cards A1–A8, A11, A13 e A14 foram fechados contra o `mock-llm`.
- **GPU e servidor real:** nada rodou com GPU. Uma única vez, por engano, uma instância do app consultou a lista de modelos e o status do servidor real, por uns 25 s, sem inferência. Veja a nota no A10.
- **Commits:** a fase 2 e os cards de 28/11 estão no commit local `a8cda1c` do `main`, sem o `design/`. O repositório não tem remoto. Commit só quando o dono pedir.
- **Atenção:** o `desktop` não compila nesse commit. Faltam as 2 linhas do A3 em `apps/desktop/src/real/mod.rs`, que serão aplicadas quando o design do Codex terminar.
- **Pendente do dono em `design/`:** os ajustes de design feitos com o GPT (Pergaminho v2) também não foram commitados. Veja A9.

## Como pegar uma tarefa
1. Escolha um card com **Estado: aberto** cujas dependências estejam prontas.
2. Mexa só nos arquivos listados em **Arquivos**. Se precisar de outro, registre no card e combine antes.
3. Ao terminar, rode o que está em **Testes**, marque o card como "feito em <data>" e anote o que ficou.
4. Cards com **Autorização** diferente de "não" esperam o OK do dono para a parte indicada.

## Grupos que podem rodar em paralelo (sem arquivos em comum)
- **Grupo 1:**
  - A1 (`crates/engines/src/launch.rs`, `opencode.rs`)
  - A5 (`crates/memory/src/broker.rs`)
  - A11 (`apps/central-mcp`)
  - A13 (`crates/app-core/src/settings.rs`)
- **Grupo 2:**
  - A3 (`apps/desktop/ui`, Tauri e `src/commands.rs`)
  - A2 (`scripts/`, empacotamento)
- **Grupo 3, depois do Grupo 2:** A6 e A7 mexem em `apps/desktop` e em `crates/memory`, então rodam em sequência.
- **Precisam da GPU e do OK do dono:** A15 e o fim do A4.

---

## A1. O seletor de esforço chega aos motores de agente
- **Estado:** feito em 28/11 nos motores. O teste do `desktop` espera o patch do A3 em `real/mod.rs`.
- **O que cada motor manda** (provado pelos corpos gravados em `apps/spike-acp/tests/effort_headers.rs`):
  - **OpenCode:** `reasoning_effort` via `options.reasoningEffort` na entrada do modelo. O `"reasoning"` do modelo continua `false`: com `true`, o OpenCode abre a sessão na variante `low` e ignora o pedido.
  - **Codex:** `reasoning.effort` via `model_reasoning_effort`. **Sem esforço, o app escreve `"none"`:** o Codex mandava `"medium"` por conta própria para modelo desconhecido, e o edge recusa (400) esforço em modelo sem `reasoning`.
  - **Claude:** `output_config.effort` via `CLAUDE_CODE_EFFORT_LEVEL`. Sem efeito real hoje: o gateway Anthropic do edge descarta `output_config` e `thinking`. Sem a variável, o CLI manda `"high"` por padrão, também descartado.
- **No app** (`apps/desktop/src/real/agent.rs`): o esforço só vai quando o modelo tem `capabilities.reasoning`, como no chat. Ele faz parte do `SessionKey`: mudar o esforço troca a sessão.
- **Testes:** `cargo test -p engines` (17) e `-p spike-acp --test effort_headers` (9, nenhum motor pulado).
- **Ficou:** o esforço do Claude depende de o servidor repassar `output_config`. Isso vai para o backlog do servidor.
- **Contexto original:**
- **Objetivo:** o esforço (Baixo, Médio, Alto) já vai para o chat como `reasoning_effort` (`apps/desktop/src/real/chat.rs`, `effort_label`). No modo agente, porém, ele não chega a nenhum motor.
- **Arquivos:**
  - `crates/engines/src/launch.rs`: `ModelEndpoint` ganha `effort: Option<String>`;
  - `crates/engines/src/opencode.rs` (`config_for`);
  - `crates/engines/src/launch.rs` (`codex_config_toml` e o ambiente do Claude);
  - `apps/desktop/src/real/agent.rs` (`model_endpoint`).
- **Pontos de partida (confira cada um no código ou na documentação do motor antes de usar):**
  - **Codex:** `model_reasoning_effort = "low|medium|high"` no `config.toml`.
  - **OpenCode:** opções do modelo no provider dentro de `OPENCODE_CONFIG_CONTENT` (por exemplo `options.reasoningEffort`).
  - **Claude:** variável de ambiente ou configuração de pensamento do Claude Code. Veja também como o gateway Anthropic do edge traduz `thinking` para o llama.cpp: `C:\IA\IA_local_server\internal\edge\anthropic.go`.
- **Pronto quando:** cada motor envia ao `mock-llm` o campo de esforço correspondente, e um teste prova isso pelos corpos gravados (`Recorded.body`).
- **Testes:**
  - `cargo test -p engines -p spike-acp`;
  - um teste novo por motor em `apps/spike-acp/tests/`.
- **Autorização:** não.

## A2. Empacotar o app com a ponte e os adaptadores
- **Estado:** passo 1 feito em 28/11.
  - O `scripts/empacotar.ps1` rodou e montou `dist/IA_SH_2/`, com 991 MB:
    - `desktop.exe` release, com 19,8 MB;
    - `central-mcp.exe`, com 5,4 MB;
    - `modelos.toml`;
    - `.tools`.
  - O `dist/IA_SH_2/desktop.exe` abriu sem `IA_SH_CENTRAL_MCP` e sem `IA_SH_TOOLS`. Os dados ficaram numa pasta temporária, e o edge apontou para uma porta fechada. O processo ficou de pé, criou os bancos e o log saiu vazio.
  - Pelo código, a ponte é achada ao lado do executável, e o `.tools`, na pasta dele.
  - A janela não foi vista, porque o dono negou o acesso de tela ao executável empacotado.
- **O que existe:** `scripts/empacotar.ps1`.
  - Compila em release `desktop` e `central-mcp`, respeitando `CARGO_TARGET_DIR`.
  - Monta `dist\IA_SH_2\` com `desktop.exe`, `central-mcp.exe`, `modelos.toml` e `.tools\`, que tem cerca de 1 GB.
  - Opções: `-SkipTools`, `-SkipBuild` e `-Out`, que precisa ficar dentro de `dist\`.
  - Não apaga nada. `/dist/` foi para o `.gitignore`.
  - O app já acha a ponte ao lado do executável e o `.tools` na pasta dele, sem mudança de código.
- **Ficou:**
  - Rodar o script.
  - Abrir o `desktop.exe` com um `APPDATA` temporário apontado para uma porta fechada.
  - O MSI e o `tauri-cli`, que pedem OK.
- **Contexto original:**
- **Objetivo:** hoje o `central-mcp.exe` só é encontrado quando está ao lado do executável (`resolve_central_mcp` em `apps/desktop/src/real/mod.rs`) ou em `IA_SH_CENTRAL_MCP`. Os adaptadores Node vêm de `.tools/` ou de `IA_SH_TOOLS`. Sem a ponte, o agente roda sem memória e mostra um aviso.
- **Arquivos:**
  - `scripts/empacotar.ps1` (novo);
  - `apps/desktop/tauri.conf.json` (o bloco `bundle` hoje está com `active: false`).
- **Caminho sugerido:**
  1. Primeiro, um script sem dependência nova. Ele compila em release `desktop` e `central-mcp` e monta `dist/IA_SH_2/` com `desktop.exe`, `central-mcp.exe` e `modelos.toml`. Os adaptadores entram por `.tools` copiado ou por um passo de `npm install --prefix`.
  2. Depois, se o dono quiser um instalador: `bundle.externalBin` do Tauri, com o nome do binário levando o sufixo do alvo (`central-mcp-x86_64-pc-windows-msvc.exe`). Isso exige o `tauri-cli`, que é download novo.
- **Pronto quando:** `dist/IA_SH_2/desktop.exe` abre, encontra a ponte e mostra "servidor não está rodando" quando o edge está parado.
- **Autorização:** só para instalar o `tauri-cli` ou gerar um MSI.

## A3. Configurações: pasta de trabalho, skills do Claude e esforço
- **Estado:** feito em 28/11. As 2 linhas de `real/mod.rs` entraram junto com a interface Ahri. O `cargo test -p desktop` tem 40 testes verdes, e o clippy está limpo.
- **O que existe:**
  - O comando `workdir_pick` abre o diálogo nativo de pasta pela API Rust do `tauri-plugin-dialog` 2.7.3. A UI não ganhou nenhuma permissão `dialog:*`, só `allow-workdir-pick`.
  - O botão "Escolher…" fica ao lado do campo, que continua editável.
  - O interruptor "Claude carrega minhas skills e hooks" vem ligado por padrão.
  - Na prévia do navegador, o botão usa uma pasta de exemplo.
- **Testes:** 38 passaram, numa cópia com o patch.
- **Ficou:** abrir o diálogo nativo no app real. A UI não tem tema escuro.
- **Contexto original:**
- **Objetivo:**
  - Seletor de pasta para `agent_workdir`. Hoje é um campo de texto, e o modo agente se recusa a rodar sem ele.
  - Um interruptor "Claude carrega minhas skills e hooks" (`claude_load_user_config`, padrão ligado por decisão do dono).
- **Arquivos:**
  - `apps/desktop/ui/{painel.html,configuracoes.js,configuracoes.css,api.js}`;
  - `apps/desktop/src/commands.rs`;
  - `apps/desktop/Cargo.toml`;
  - `apps/desktop/capabilities/main.json`.
- **Caminho sugerido:** usar o `tauri-plugin-dialog` (crates.io) com só a permissão `dialog:allow-open`, em modo diretório. Ou um comando Rust que abra o diálogo nativo. Não abra outras permissões de plugin e mantenha a CSP.
- **Pronto quando:** a pasta escolhida aparece em `settings.toml`. O interruptor muda o que `apps/desktop/src/real/agent.rs` passa para `isolated_command_with`.
- **Testes:** `cargo test -p desktop`, mais a conferência visual com a prévia em `apps/desktop/ui`.
- **Autorização:** não.

## A4. Modo agente do Claude e do Codex pelo app completo
- **Estado:** feito em 28/11.
- **O que mudou:**
  - `Deps.claude_user_dir` diz de onde o Claude importa skills e hooks. Em produção é `~/.claude`. Nos testes é uma pasta falsa, com skill, hook, credencial e `bypassPermissions` de mentira.
  - O app só importa essa configuração quando o motor é o Claude.
- **Testes nos três motores, pelo `RealBackend`** (`apps/desktop/src/real/tests.rs`):
  - reuso de sessão e histórico;
  - rota e chave certas: Claude em `/v1/messages` com a chave do gateway, os outros com a de inferência;
  - permitir uma vez e negar, com o arquivo escrito ou não;
  - a permissão não passa para o turno seguinte, e um pedido sem resposta é negado quando o prazo acaba;
  - memória liberada e negada pela ponte real, com auditoria.
- **Só no Claude:** o interruptor ligado importa a pasta falsa, e nunca a real nem a credencial; desligado, não importa nada; trocá-lo troca a sessão.
- **Só no Codex:** sem esforço vai `"none"`; com `reasoning`, vai o esforço pedido.
- **Resultado:** `cargo test -p desktop` com 74 testes, junto com o A6, nenhum motor pulado. Não apareceu defeito no app.
- **Ficou:**
  - "permitir na sessão" fazendo o motor parar de perguntar;
  - o esforço do Claude e do OpenCode conferido pelo app.
- **Contexto original:**
- **Objetivo:** os testes do `RealBackend` (`apps/desktop/src/real/tests.rs`) só cobrem o OpenCode. Pela sessão de motor (`apps/spike-acp/tests/session.rs`), o Claude e o Codex já passam.
- **Arquivos:** `apps/desktop/src/real/{tests.rs,agent.rs}`.
- **Pontos de atenção:**
  - O Claude usa a rota Anthropic do edge com a credencial `claude-gateway`. Nos testes, use uma chave falsa por ambiente.
  - O Claude adia as ferramentas MCP: o modelo precisa chamar `ToolSearch` antes. O `mock-llm` já trata isso.
  - O Codex encerra uma rodada negada como `Cancelled`.
  - O Codex não pede permissão para ferramentas MCP, só a concessão de memória.
- **Pronto quando:** existem testes equivalentes aos do OpenCode (reuso de sessão, permissão uma vez ou negada, eventos de ferramenta, arquivo escrito ou não) para o Claude e o Codex.
- **Autorização:** não para o mock. A rodada com modelo real entra no A15.

## A5. Restringir o named pipe ao usuário atual
- **Estado:** feito em 28/11.
- **O que mudou:** `crates/memory/src/pipe_security.rs` monta o descritor `D:P(A;;GRGW;;;<SID do usuário>)`. É uma DACL protegida, com um único ACE. O `GENERIC_WRITE` já cobre `FILE_CREATE_PIPE_INSTANCE`. Toda instância do pipe, inclusive as do laço de aceite, nasce com esse descritor e com `reject_remote_clients(true)`. Sem descritor, o `bind` falha.
- **Testes:** um teste lê a DACL de volta (`GetSecurityInfo`) e acha 1 ACE, do usuário, protegida. Outro faz 6 conexões seguidas. Os testes da ponte passam com os três motores.
- **Ficou:** não foi testado que outro usuário fica de fora, porque não há outra conta para tentar. Processos do mesmo usuário continuam passando, e quem os barra é o token por sessão.
- **Contexto original:**
- **Objetivo:** o pipe de concessões (`crates/memory/src/broker.rs`, `Broker::bind`) usa as permissões padrão do Windows. Hoje quem protege é o token por sessão. O objetivo é que só o usuário dono do processo consiga abrir o pipe.
- **Arquivos:** `crates/memory/src/broker.rs` e `crates/memory/Cargo.toml` (`windows-sys`).
- **Caminho sugerido:**
  1. Montar um descritor de segurança a partir de SDDL com o SID do usuário atual: `ConvertStringSecurityDescriptorToSecurityDescriptorW`, com uma DACL só para o usuário e `GENERIC_READ|GENERIC_WRITE`.
  2. Criar o pipe com `ServerOptions::create_with_security_attributes_raw` do tokio, que é `unsafe`. Documente o invariante.
  3. Manter `reject_remote_clients(true)`.
- **Pronto quando:** um teste confirma que o pipe abre para o próprio usuário. A DACL é lida de volta (`GetSecurityInfo`) e só tem o SID do usuário. Os testes do broker continuam verdes.
- **Autorização:** não.

## A6. Tela de memória: perfil, projetos, memórias e auditoria
- **Estado:** feito em 28/11.
- **Comandos**, cada um com uma permissão `allow-*`:
  - memórias: `memory_list`, `memory_save` e `memory_delete`;
  - projetos: `project_list`, `project_save` e `project_delete`;
  - perfil: `profile_get`, `profile_set` e `profile_delete`;
  - auditoria: `audit_recent`. Não existe comando que edite ou apague a auditoria.
  - A validação fica num lugar só (`backend.rs`), com limites alinhados aos cortes da ponte.
- **Tela:** é a página de memória da Ahri (`ui/memoria.js` e `memoria.css`).
  - Abas Perfil, Projetos, Memórias e Auditoria, com busca. Apagar pede confirmação na própria linha.
  - A auditoria mostra os itens entregues como lista. Ela nunca mostra o token nem o id de sessão.
  - O fluxo de concessão continua igual.
- **Testes:** 16 novos, entre eles o de ponta a ponta. Uma memória cadastrada pela tela é achada pelo OpenCode com `memoria_buscar`, e o `audit_recent` mostra a leitura com o id. O `memory` ganhou `list_memories` e `count_memories` (43 testes).
- **Ficou:**
  - Não há paginação: a lista vai até 1000 memórias.
  - Uma chave do perfil não se renomeia: é preciso apagar e criar de novo.
  - A tela foi conferida só no navegador, não no app Tauri.
- **Contexto original:**
- **Objetivo:** hoje a memória só existe pela API (`MemoryStore`). O dono precisa ver, criar, editar e apagar perfil, projetos e memórias, e consultar a auditoria (quem leu o quê e quando, e o que foi negado).
- **Arquivos:**
  - `apps/desktop/src/{backend.rs,commands.rs,real/mod.rs,demo.rs}` com comandos novos: `memory_list`, `memory_save`, `memory_delete`, `profile_get`, `profile_set`, `audit_recent`;
  - `apps/desktop/build.rs` e `capabilities/main.json` (registrar os comandos);
  - `apps/desktop/ui/*`.
- **Regras:**
  - Só o app escreve no banco.
  - A ponte MCP continua só leitura.
  - Apagar pede confirmação na UI.
  - A auditoria não pode ser editada.
- **Pronto quando:** dá para cadastrar uma memória na UI e encontrá-la pelo `memoria_buscar` de um agente com concessão. A auditoria mostra a leitura.
- **Autorização:** não.

## A7. Guardar as conversas
- **Estado:** feito em 28/11, com o banco e a ligação. `cargo test -p desktop` passa com 89 testes, nenhum motor pulado, e clippy e fmt estão limpos.
- **Ligação** (`apps/desktop/src/real/history.rs` e `ui/conversas.js`):
  - **O que é gravado:** em `chat_send`, a fala do usuário antes de rodar. A resposta em `Completed`; o parcial não vazio em `Cancelled`; nada do assistente em erro. Raciocínio e ferramentas não entram.
  - **Histórico do chat:** o backend real monta pelo banco e ignora o `history` da UI.
  - **Agente:** uma sessão nova numa conversa com mensagens recebe, só no primeiro prompt, o bloco "Contexto desta conversa até aqui:", com as mensagens mais recentes que cabem em 12.000 caracteres.
  - **Modo:** a conversa fica no modo em que nasceu.
  - **Comandos:** `conversation_list`, `conversation_get`, `conversation_rename` e `conversation_delete`. O último também fecha a sessão de agente.
  - **Barra lateral:** "Recentes" lista as conversas reais, e "Projetos" vem da memória. "Fixados" e as conversas de exemplo saíram, e o rodapé de prévia só aparece fora do Tauri.
  - **Teste de separação:** um teste confere que o texto das conversas não aparece no `memoria.db`.
- **Ficou:**
  - a conversa não se liga a um projeto;
  - não há busca nem fixar;
  - ao reabrir uma conversa de agente, aparece só o texto, sem ferramentas e permissões do passado;
  - o `session/load` do ACP não foi verificado.
- **Conferência no app Tauri:** não houve. O "Spotifast", fixado por cima, impediu os cliques. O fluxo foi conferido no navegador pelo agente e pelos testes.
- **O que existe:** `app_core::conversations::ConversationStore`, em `%APPDATA%\IA_SH_2\conversas.db`.
  - Recusa um arquivo chamado `memoria.db`.
  - Usa `foreign_keys`, `secure_delete` e `user_version = 1`.
  - Operações: `create`, `append_message`, `list_recent`, `get`, `rename` e `delete`.
  - O id vem de quem chama (o `conversationId` da UI), com até 128 bytes. A API é síncrona: em tokio, chame em `spawn_blocking`.
  - Testes: `cargo test -p app-core` (43, 12 do módulo).
- **Falta na ligação:**
  - Gravar a mensagem do usuário ao enviar e a do assistente ao fim do stream. Decidir o que fazer com uma resposta parcial em erro ou cancelamento.
  - Comandos para a barra lateral listar, abrir, renomear e apagar conversas.
  - No chat, montar o histórico pelo banco e não mais pelo que a UI reenvia, sem duplicar a mensagem atual.
  - No agente, uma conversa antiga ganha sessão nova, que não conhece o histórico. É preciso reinjetar o contexto. O `session/load` do ACP não foi verificado.
  - Tirar as sobras de demonstração da interface Ahri, que aparecem também no app real:
    - as conversas fixas da barra lateral ("Pensar a interface do projeto", "Organizar minhas referências", "Comparar os motores de agente");
    - o rodapé "Prévia Ahri · conteúdo de demonstração";
    - o envio a partir de "Nova conversa", que hoje cai na conversa fixada de exemplo.
- **Contexto original:**
- **Objetivo:** hoje as conversas vivem só na aba (a UI reenvia o histórico). Elas precisam persistir entre aberturas do app, e a barra lateral precisa listar as recentes e os projetos de verdade.
- **Arquivos:**
  - um módulo novo, por exemplo `crates/app-core/src/conversations.rs` ou um crate próprio;
  - `apps/desktop/src/*`;
  - `apps/desktop/ui/*`.
- **Regra importante:** as conversas ficam num banco separado (por exemplo `%APPDATA%\IA_SH_2\conversas.db`), e não no `memoria.db`. A ponte MCP só pode alcançar a memória que o dono cadastrou, nunca o histórico.
- **Pronto quando:**
  - abrir o app de novo mostra as conversas anteriores;
  - a sessão de agente de uma conversa antiga é recriada sob demanda (o `AgentSession` não sobrevive ao fechamento do app);
  - apagar uma conversa a remove do banco.
- **Autorização:** não.

## A8. Rotular o tráfego dos motores no edge
- **Estado:** feito em 28/11.
- **O que mudou:** os três motores mandam `X-CIA-Client: ia-sh-2` em toda requisição. O teste confere todas as requisições gravadas, não só as de geração.
  - Claude: `ANTHROPIC_CUSTOM_HEADERS`.
  - Codex: `http_headers` no provedor.
  - OpenCode: `headers` nas opções do provedor.
  - As constantes são `engines::CLIENT_HEADER` e `engines::CLIENT_LABEL`.
- **Nome:** ficou `ia-sh-2`. O edge do `feat/edge-gate-fifo` aceita qualquer rótulo explícito válido, e o cabeçalho vale mais que o palpite pelo User-Agent, então o servidor não precisa de mudança. A constante `clientCentralApp = "ia-sh"` de lá só serve ao palpite pelo User-Agent. Renomear é opcional, no S1.
- **Contexto original:**
- **Objetivo:**
  - O app envia `X-CIA-Client: ia-sh-2` nas requisições dele, mas os motores (opencode, claude, codex) falam direto com o edge, e o edge os rotula pelo User-Agent. No status, então, não dá para saber se o agente do app está usando a vaga.
  - O servidor conhece o rótulo `ia-sh` (`clientCentralApp` em `internal/edge/clients.go`, no branch `feat/edge-gate-fifo`), mas o app envia `ia-sh-2`. Combine um nome só com o card S1 do backlog do servidor.
- **Arquivos:** `crates/engines/src/{launch.rs,opencode.rs}` e `crates/edge-client/src/lib.rs` (se o nome mudar).
- **Pontos de partida (confira cada um antes de usar):**
  - Claude Code aceita cabeçalhos extras por `ANTHROPIC_CUSTOM_HEADERS`.
  - O Codex aceita `http_headers` no provider do `config.toml`.
  - O OpenCode aceita `headers` nas opções do provider.
- **Pronto quando:** o `mock-llm` recebe `X-CIA-Client` em toda requisição de cada motor, provado por `Recorded.headers`.
- **Autorização:** não.

## A9. Higiene do design antes de qualquer push
- **Estado:** feito em 28/11. A pedido do dono, o design entrou no commit `f32fb92`:
  - o Pergaminho v2;
  - o `design/ahri/` (guia e 34 capturas) e o `docs/RESULTADOS-INTERFACE-AHRI.md`, trazidos do branch do Codex.
  - O nome completo do dono no preview do Pergaminho foi trocado por "Usuário" antes do commit.
  - Depois, saiu o token `font-pplxsans`, que nada usava: do `tokens.json`, do `tokens.css` regenerado, da cópia do app e das notas. O README do design passou a usar a porta 8765, a mesma do `pergaminho-preview` no `.claude/launch.json`.
- **Interface definitiva (28/11):** é a "Ahri", feita pelo Codex no branch `codex/ahri-ui-preview-20261128`, na worktree `IA_SH_2-ahri-ui`.
  - Ela entrou em `apps/desktop/ui/` por merge de três vias, arquivo por arquivo, sem `git merge`: base `ef8cec9`, `main` com o A3 e `275ac88`. Não houve conflito.
  - Só as 3 imagens de `assets/ahri/` (3,8 MB) ficaram no branch, porque a interface ativa não as usa.
  - Foi conferida no app Tauri, em modo de demonstração: WebView2 com a CSP do app, envio pela ponte IPC, temas claro e escuro, e o log sem erros.
- **Pergaminho:** é o design system anterior. Fica no repositório como referência, mas o app usa a Ahri.
- **Ficou:** nada.

## A10. Medir o peso do app
- **Estado:** parcial em 28/11.
- **Medido:** o app parado por 10 minutos (`dist/`, modo de demonstração).
  - A memória em uso total fica estável em uns 395 MB, e a privada em uns 275 MB, em 7 processos.
  - O processo do app fica em 30 MB, e o resto é do WebView2.
  - A tabela e a recomendação estão em `docs/RESULTADOS-FASE-2.md`: não mexer no WebView2 agora.
- **Falta:**
  - Medir com conversa longa e com sessão de agente aberta. As duas precisam de interação na janela, e o acesso de tela foi negado ao executável empacotado e bloqueado por uma janela fixada por cima.
  - Decidir depois se vale encerrar sessões de agente ociosas.
  - O script de medição está em `scripts/medir-ram.ps1`.
- **Nota (28/11):** numa tentativa de trazer a janela de teste para a frente, uma segunda instância do app abriu sem as pastas temporárias. Por uns 25 s, ela consultou a lista de modelos e o status do servidor real, sem inferência, e criou um `conversas.db` vazio em `%APPDATA%\IA_SH_2`. Para testes, o app só abre pelo terminal, com pastas temporárias.
- **Contexto original:**
- **Objetivo:** com o WebView2, o app soma ~361 MB de RAM, dos quais ~183 MB são privados. O processo do app é de 35 MB. Falta medir com o app ocioso por 10 min, com conversa longa e com sessão de agente aberta. Depois, avaliar opções do WebView2 (`additionalBrowserArgs` no `tauri.conf.json`) e se vale encerrar sessões de agente ociosas (hoje são até 3 por conversa, guardadas).
- **Pronto quando:** existe uma tabela de medições em `docs/RESULTADOS-FASE-2.md` ou num relatório novo, com a recomendação.
- **Autorização:** não. O servidor fica parado, e o app roda em modo real mostrando "servidor parado" ou em `IA_SH_DEMO=1`.

## A11. Acentos embaralhados nas descrições MCP vistas pelo Codex
- **Estado:** não reproduzido em 28/11, com teste de regressão.
- **O que se viu:**
  - O Codex (adaptador 2.12.1) manda as 4 descrições em UTF-8 correto ao `mock-llm`, inclusive sob `chcp 850`, `1252` e `437`.
  - O stdout do `central-mcp` é UTF-8 limpo.
  - O relato original pode ter sido de exibição (console com outra página de código), de outra versão do Codex ou da UI.
- **Teste:** o `bridge()` de `mcp_bridge.rs` compara cada descrição recebida com a esperada, em todo motor.
- **Ficou:** rever no A15, com o Codex e um modelo reais.
- **Contexto original:**
- **Objetivo:** o Codex mostra as descrições das ferramentas do `central-mcp` com os acentos quebrados (mojibake). Os resultados das ferramentas chegam certos.
- **Arquivos:** `apps/central-mcp/src/*` e um teste em `apps/spike-acp/tests/mcp_bridge.rs`.
- **Caminho sugerido:** capture com `IA_SH_ACP_TRACE=1` e com o corpo gravado pelo `mock-llm`. Veja se o defeito está no stdout do `central-mcp` (UTF-8 garantido?) ou na leitura do Codex. Se for do Codex, contorne no texto: descrições sem acento ou com escape, o que for mais limpo.
- **Autorização:** não.

## A12. Travamento do Hermes (adiado pelo dono)
- **Estado:** adiado. Só comece se o dono pedir.
- **Sintoma:** depois de uma escrita aprovada, o Hermes trava em "Creating new local environment" (`tools/environments/local.py`). O `HERMES_GIT_BASH_PATH` não resolveu.
- **Hipóteses:**
  - o `bash.exe` do WSL em WindowsApps, que vem antes no PATH;
  - `_find_bash` recusando o Git do sistema;
  - o bash de login herdando o stdin do ACP;
  - o `.bashrc` do dono.
- **Como reativar para testar:** `IA_SH_ENABLE_HERMES=1`. O teste de permitir escrita fica com `#[ignore]` em `apps/spike-acp/tests/engines_mock.rs`.

## A13. Configurações mais tolerantes
- **Estado:** feito em 28/11.
- **O que mudou:** o `settings.toml` é lido primeiro como tabela TOML. Se algum valor não serve (enum inválido ou tipo errado, inclusive dentro de `[profile]`), o app parte dos padrões e aceita um campo por vez. Cai só o que é inválido, e o aviso diz qual (`effort = "enorme"`). O `.bak` ficou só para o arquivo que nem é TOML. O arquivo não é regravado na leitura.
- **Testes:** `cargo test -p app-core` (31 testes, 4 novos) e clippy limpo.
- **Ficou:** nada.

## A14. A auditoria registra o que foi entregue
- **Estado:** feito em 28/11. Falta rodar o `cargo test -p desktop`, que espera o patch do A3.
- **Protocolo (aditivo no v1):**
  - O pedido ganha `notify_delivery: true`.
  - A permissão volta com `audit_id`.
  - A ponte manda `{"type":"delivered","audit_id","result_ids"}` pela mesma conexão e recebe `{"ack":"delivered"}` ou `{"ack":"ignored"}`. Essa resposta não tem `decision`, então nunca é lida como permissão.
- **Regras:**
  - O aviso só preenche `result_ids` de uma permissão que aquela conexão recebeu, uma vez.
  - Token errado, sessão errada, aviso repetido ou aviso desconhecido viram `ack ignored` e uma linha `delivered_*` na auditoria.
  - Se a ponte prometeu avisar e a conexão fechou sem o aviso, a auditoria ganha uma linha `delivery_unconfirmed`.
  - Pontes antigas recebem a mesma resposta de antes, byte a byte.
  - A lista guarda no máximo 100 ids, cada um com até 64 caracteres.
- **Testes:** `memory` (42), `central-mcp` (8) e `mcp_bridge` (6). Na ponte, permitir grava `("allow_once","1")` e negar grava `("deny","")`.
- **Ficou:** uma leitura com zero resultados não se distingue de uma ponte antiga. O A6 deve mostrar `result_ids` como lista, porque ele pode trazer chaves do perfil.
- **Contexto original:**
- **Objetivo:** a coluna `result_ids` da auditoria fica vazia, porque o broker só vê o pedido. A ponte deve mandar um segundo aviso, "entregue", com os ids devolvidos.
- **Arquivos:**
  - `crates/memory/src/broker.rs`: mensagem nova do protocolo v1, aditiva;
  - `apps/central-mcp/src/server.rs`.
- **Regra:** o aviso de entrega nunca conta como permissão. Se ele falhar, a leitura já aconteceu, e o broker registra a falha.
- **Autorização:** não.

## A15. Primeira rodada com modelo real (precisa da GPU)
- **Estado:** preparado em 30/11; bloqueado até o "start" do dono.
- **Preparo (30/11):**
  - o roteiro está em [`ROTEIRO-TESTES-LLM.md`](ROTEIRO-TESTES-LLM.md): o que falta antes, o checklist da noite, a ordem das rodadas e quando parar;
  - o teste ao vivo `apps/desktop/src/real/tests_live.rs` faz o roteiro abaixo pelo backend real e grava `RESUMO.md` e `resultados.jsonl` em `target/ao-vivo/<data>`. Ele é `#[ignore]` e só começa com `IA_SH_LIVE=1`;
  - travas: dados temporários; nunca o `~/.claude` real; a interface do teste só libera o arquivo combinado e as ferramentas da memória; o controle do servidor é o falso; ele recusa o servidor ocupado;
  - provado sem servidor: as travas (4 testes) e a saída antes de qualquer conexão sem a variável;
  - **ainda não rodou contra o servidor real.** Com o servidor atual (`dfa7668`) ele cobre chat, agentes, permissões, memória e cancelamento; os degraus dependem do deploy do `feat/context-tiers-edge`.
- **Pré-requisitos:**
  - o servidor com o branch `feat/edge-gate-fifo` em produção (veja o backlog do servidor);
  - o edge ocioso;
  - o Eigent e o Claude Local fechados.
- **Roteiro:**
  1. Chat com o modelo público (Gemma 4 12B QAT).
  2. Modo agente com o OpenCode e um modelo de agente que já tenha `function_calling` (hoje `qwen38-27b-agent-128k`), numa pasta de teste descartável.
  3. Repetir com o Claude e o Codex.
  4. Concessão de memória liberada e negada.
  5. Cancelar no meio.
- **O que medir:** tempo até o primeiro token, t/s, RAM e VRAM (com `C:\IA\tmp\ram-otimizacao-20261127\Medir-Memoria.ps1`), e o peso do prompt de sistema de cada motor (`--dump-requests` no `spike-acp`).
- **Pronto quando:** existe um relatório `docs/RESULTADOS-FASE-3.md` com os números e os problemas encontrados.
- **Autorização:** sim, o "start" do dono para usar a GPU.

## A16. Papéis dos modelos (chat, agente, ambos)
- **Estado:** contínuo.
- **Onde:** `apps/desktop/modelos.toml`. Uma cópia em `%APPDATA%\IA_SH_2\modelos.toml` substitui a embutida. Vale a primeira regra que casar com o nome do modelo, e um modelo sem regra só aparece no chat.
- **Classificação do dono (28/11):**
  - **Ambos:** gpt-oss-20b, Swift-1.5 Qwen3.8, Qwen 3.8 byteshape, Qwen 3.6, Qwen 3.8.
  - **Agente:** gemma-4-26B-A4B-agentic, Coding-Monkey.
  - **Só chat:** Gemma Uncensored, HauhauCS, Grug, Inkling. O Inkling ainda não foi avaliado para agente.
  - **Mudança de 29/11:** o Gemma 4 12B QAT passou a "ambos", por causa do degrau 1M experimental no chat e no agente. A regra do gpt-oss passou a casar com o id `gptoss-...`.
- **Ao mudar:** quando a campanha com GPU aprovar ou reprovar um modelo, atualize a regra e os testes de `crates/app-core/src/roles.rs`.

## A17. Perfis por modelo: contexto adaptável e ajustes de chat e agente
- **Estado:** a parte do app foi feita em 29/11, contra o `mock-llm`. A do servidor está em andamento (backlog do servidor, S2/S3). O contrato está em [`CONTRATO-PERFIS.md`](CONTRATO-PERFIS.md).
- **O que existe no app:**
  - **Preferências:** `crates/app-core/src/{profiles,model_prefs}.rs` guardam as suas sobrescritas por modelo e modo em `%APPDATA%\IA_SH_2\model-prefs.toml`. O "Liberar esforço experimental" fica no `settings.toml`.
  - **Cliente do servidor:** `crates/edge-client/src/profile.rs` lê o bloco `cia`, os cabeçalhos de degrau e o erro de estouro.
  - **Chat:** manda `X-CIA-Context` e `X-CIA-Sampling` e ajusta o histórico à janela do degrau. Num estouro, apara e tenta de novo uma vez.
  - **Motores** (OpenCode, Claude, Codex): levam os dois cabeçalhos em toda chamada, com a janela e o ponto de compactação de cada motor. O `SessionKey` reinicia a sessão quando um ajuste muda.
  - **Proteção contra repetição:** quando o contexto estoura, o OpenCode repete a mesma chamada sem parar. O app cancela o turno que fica 90 s sem avançar.
  - **Interface Ahri:** submenus Contexto e Esforço, o interruptor experimental e "Ajustes por modelo" nas configurações. As capturas estão em `design/ahri/evidencias/perfis-*.jpg`.
- **Limitações conhecidas:**
  - **Compactação do Claude:** ele compacta em `janela − min(saída, 20000) − 13000`, antes do ponto do degrau. Em janelas pequenas, ele também esconde as descrições das skills importadas.
  - **Migração do esforço:** o esforço global antigo pode virar um nível que não é livre num modelo pesado. Nesse caso aparece um aviso por execução, e o app usa o padrão.
- **Falta (com GPU, depois do "start"):** os itens 1 a 8 da seção de GPU do plano aprovado. Em resumo: medir cada degrau e o 1M experimental, confirmar o estouro e a subida de degrau no servidor real, e conferir que cada campo de amostragem chega ao llama.cpp.
- **Autorização:** sim, para a GPU.

## A18. Painel do servidor, velocidade e anel de contexto
- **Estado:** feito em 29/11, contra o `mock-llm` e na prévia do navegador. Pedido e aprovado pelo dono; registrado em `design/ahri/README.md`.
- **Interface** (`ui/servidor.js`, `ui/servidor.css`, `painel.html`):
  - painel "Servidor" à direita, com estado, recursos (a lente e o veredicto "cabe / não cabe" do monitor), sensores, avisos e modelos;
  - depois do seletor de modelo, a velocidade e o anel de contexto, que só mostra (balão no hover e no foco);
  - o motor virou o submenu "Motor" do menu de modelos, nos dois modos;
  - **página completa** (`ui/servidor-pagina.js`), aberta por "Painel do servidor" no menu do usuário: Visão geral, Modelos (com as habilidades de cada modelo), Requisições e Conexão. É a UX do `feat/monitor-ux` no padrão do app, só de leitura.
- **Backend:**
  - comando `server_detail` para a página completa: o resumo do painel, o snapshot do monitor como veio (ou o status e a telemetria do edge) e os endereços;
  - comando `server_snapshot` (`src/server_view.rs`, `src/real/server.rs`): lê o snapshot do monitor (`/api/snapshot`, 5 portas acima do edge, ou `monitor_url` no `settings.toml`). Sem o monitor, usa o status e a telemetria do edge (`/api/v1/inference`). Só o plano de controle, sem a chave de inferência;
  - modo agente: durante o turno, o app lê a telemetria do edge a cada 1 s e manda `ChatEvent::Metrics` (velocidade e contexto da última chamada do motor). A janela vai no começo do turno. No chat, a velocidade e o contexto saem do `usage` do stream.
  - `mock-llm` ganhou `set_inference` e `set_monitor_snapshot` (só acréscimo).
- **Testes:** `cargo test -p desktop` (120, inclusive `tests_server`, com o OpenCode), `-p edge-client`, `-p app-core`, `-p mock-llm`; clippy e fmt limpos.
- **Ficou:**
  - conferir no app Tauri e com o monitor e o edge reais (precisa do OK do dono);
  - uma conversa reaberta mostra o anel vazio até a próxima resposta (o contexto não é guardado);
  - o contexto do agente é o da última chamada do motor; a compactação de cada motor não aparece no anel;
  - o `context_tokens` da requisição em andamento é a janela, não o prompt: durante a leitura do prompt, o painel não mostra quantos tokens entram;
  - a página completa não carrega nem troca modelos (fica no monitor) e não exporta a Rodada (o app não tem permissão de arquivo).
- **Contrato com o servidor:** o app lê campos do `/api/snapshot` do monitor e do `/api/v1/inference` do edge. Mudanças nesses formatos devem só acrescentar (nota no S10 do backlog do servidor).

## A19. Profundidade e movimento da interface
- **Estado:** feito em 29/11 na prévia; registrado em `design/ahri/README.md`.
- **O que mudou** (`ahri.css`, `painel.js`, `ahri.js`, `ligacao.js`, `servidor.css`):
  - início com o compositor no centro, que desliza para a base na primeira mensagem (View Transitions);
  - escala de sombras em três níveis;
  - menus, diálogo e avisos com entrada curta;
  - três pontos enquanto a resposta não começa;
  - a troca de tema esmaece.
- **Ficou:** conferir no WebView2 do app (a prévia é Chromium; o WebView2 do Windows 11 também tem View Transitions e `@starting-style`).

## A20. Barra do Windows, barras animadas, Memória e Projetos
- **Estado:** feito em 29/11 na prévia e com `cargo check`/`clippy`/testes; falta o dono validar no app (ele pediu para fazer o build).
- **O que mudou:**
  - `src/title_bar.rs` e o comando `window_theme`: a barra nativa pintada pelo DWM nas cores do tema. O `windows-sys` entrou como dependência só no Windows;
  - as duas barras laterais deslizam (`servidor.css`, `ahri.css`);
  - o menu do usuário ficou só com Perfil, Painel do servidor e Todas as configurações;
  - a Memória foi reescrita (`memoria.js`, `memoria.css`) e mora só nas configurações: Personalização → Sobre você; Memória → acesso dos agentes, memórias salvas e histórico. Um pedido de agente abre as configurações em Memória, e fechar sem responder nega;
  - Projetos ganhou páginas próprias (`projetos.js`): a lista e uma página por projeto (rota `p-<id>`);
  - o `show()` passou a avisar a troca de tela com o evento `ia:route`. Com a transição de visualização, a troca acontece depois do `hashchange`; quem dependia dele (o painel completo, o anel e os projetos) agora escuta o evento.
- **Ficou:**
  - a barra de título só foi conferida na compilação; falta ver no Windows 11;
  - as conversas ainda não se ligam a um projeto (continua como no A7).

## A21. Revisão de ponta a ponta da interface
- **Estado:** feito em 29/11 na prévia, com a CSP do app injetada (a mesma do `tauri.conf.json`) e sem nenhuma violação depois das correções; falta o dono conferir no app.
- **Bugs corrigidos:**
  - **as barras de recursos ficavam vazias no app real.** O `el()` do `servidor.js` punha `style` com `setAttribute`, que a CSP (`style-src 'self'`) barra. Na prévia, sem CSP, elas apareciam. Agora a largura vai pelo CSSOM (`node.style.cssText`);
  - **telas abaixo de 760 px:** a coluna da barra lateral continuava com 260 px vazios, e no celular a conversa ficava com 115 px. A regra estreita do `ahri.css` perdia para o `.app { --nav-col }` do `servidor.css`, que vem depois. Ela foi para o `servidor.css`, depois da base;
  - **recarregar a janela numa conversa** abria o início, e clicar nessa conversa não fazia nada, porque o endereço não mudava. O `conversas.js` mostra a conversa quando a lista chega, ou limpa o endereço se ela não existe mais;
  - **a grade `.app` rolava de lado** (por foco, Ctrl+F ou `scrollIntoView`), porque o painel fechado fica além da borda. Agora é `overflow: clip`;
  - **trocar de tela depressa** deixava um `AbortError` sem tratamento no console, e a transição pulada tirava a marca `data-vt` da que ainda rodava. Agora o `withTransition` ignora o pulo, e só a transição mais recente limpa a marca.
- **Refinos visuais:** estão no `design/ahri/README.md` (seção "Revisão de ponta a ponta").
- **Auditoria dos botões e menus contra o backend** (29/11, pelo código):
  - as 30 chamadas da interface têm cada uma o seu comando Rust, registrado no `build.rs` e liberado em `capabilities/main.json`;
  - corrigido: "Copiar resposta" levava junto o texto do raciocínio;
  - corrigido (o dono viu no app): ao fechar, o menu + se empilhava numa coluna e crescia 128 px por cima da caixa de texto enquanto esmaecia. As colunas e a largura dependiam de `:popover-open`, que deixa de valer no primeiro quadro do fechamento. Agora só o `display: grid` depende dele;
  - corrigido: textos de prévia que apareciam no app ("Permitir nesta aba", o rodapé das configurações, "Alterações salvas nesta aba", a nota de Uso e desempenho). No app, o perfil só diz "salvas" depois que o backend confirma;
  - **Placeholders fora do roadmap, removidos a pedido do dono:** as abas Notificações, Conectores, Plugins e Skills, Uso e desempenho e Sobre; o menu + inteiro (seis itens "Em breve" e o anexo, que não ia para o modelo); em Conta, a foto e o nome completo. O anexo volta quando houver backend e card para ele. Veja `design/ahri/README.md` ("Fora do roadmap").
- **Barra de título sem o nome do app** (pedido do dono): `title_bar.rs` usa `SetWindowThemeAttribute` (`WTNCA_NODRAWCAPTION`); o `windows-sys` ganhou a feature `Win32_UI_Controls`. Passou em `fmt`, `clippy` e nos testes; falta ver no próximo build.

---

## A22. O IA_SH_2 na bandeja do Windows, com a central do servidor
- **Estado:** feito em 29/11 na prévia (`ui/bandeja.html` no navegador, com a CSP do app e o servidor de mentira do `api.js`) e com `fmt`, `clippy` e os testes do desktop; falta o dono conferir no app, que não foi compilado de novo a pedido dele.
- **O que mudou:**
  - `src/tray.rs`: o ícone (feature `tray-icon` do Tauri, o crate já estava no `Cargo.lock`), o menu do clique direito e a janela `bandeja`, criada oculta no `setup` (criar janelas em eventos trava no Windows). A posição junto do ícone é uma função pura, com testes. Como a janela oculta fica viva, fechar a principal chama `exit`;
  - `src/server_control.rs`: as ações, atrás da trait `ServerControl`. Carregar, trocar e descarregar vão pelo pipe de administração do edge, com o dono do pipe conferido (`GetNamedPipeServerProcessId` e o caminho do `cia-edge.exe`), sem credencial e sem o HTTP antigo. Iniciar e encerrar rodam as tarefas agendadas pelo PowerShell do sistema (caminho absoluto, nomes fixos). O Claude Desktop abre pelo `cia-tray.exe`. Os testes usam um pipe criado dentro do teste;
  - `server_view.rs` ganhou `health` (pronto, roteador, capacidade e o motivo, ambiente);
  - comandos `server_action`, `server_claude`, `tray_open` e `tray_hide`. A capacidade `bandeja` (só a janela da bandeja) é a única com as ações; a `main` não as tem;
  - a janela principal obedece ao "Painel" da bandeja pelo evento `ia:navegar`.
- **Ficou:**
  - conferir no Windows 11: a posição junto do ícone, o fechar ao perder o foco, o menu, e uma ação de verdade (só com o OK do dono, porque carrega modelo na GPU);
  - a redução de movimento das configurações do app não chega à janela da bandeja (só a do sistema);
  - o app continua fechando junto com a janela principal. Ficar só na bandeja ao fechar é uma decisão do dono.

## Decisões que esperam o dono
1. ~~Commit local da fase 2 e do design v2 (A9).~~ Feito em 28/11.
2. O atalho do ping de saúde do Claude Desktop no servidor (ADR 0026, no branch `feat/edge-gate-fifo`): manter ligado ou desligar.
3. O "start" para a GPU: A15 e a campanha de qualificação dos 5 modelos novos (backlog do servidor).
4. Instalador (A2): só o script, ou MSI com `tauri-cli`.

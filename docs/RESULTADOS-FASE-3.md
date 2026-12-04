# Resultados da Fase 3: a primeira rodada com modelos reais (03/12/2026)

Fase A do [`ROTEIRO-TESTES-LLM.md`](ROTEIRO-TESTES-LLM.md): o teste ao vivo do app (`apps/desktop/src/real/tests_live.rs`) contra o servidor instalado, de madrugada, com o PC ocioso. O dono autorizou a GPU e pediu que o agente rodasse a noite. **Servidor:** `v2-canary-20261127.1`, commit `dfa7668`, ainda sem degraus de contexto nem amostragem por modo (`perfis_no_chat` e `perfis_no_agente` falsos).

## Resumo
- **Chat (Gemma 4 12B QAT, 256k):** os 3 passos passaram, inclusive o pedido de ~116 mil caracteres (39.222 tokens).
- **Agente com o `qwen38-27b-agent-128k` (o padrão do roteiro):** não coube. O llama ficou com 9,1 GiB de VRAM dedicada e **2,1 GiB na memória compartilhada**, e o vigia parou o teste pela regra de parada do roteiro. Sem degraus, o servidor instalado carrega os 128k inteiros.
- **Agente com o Gemma 12B** (a outra opção que o dono viu na pergunta da noite): a rodada achou **dois defeitos do app**, um no Claude e um no Codex. Os dois foram corrigidos e testados de novo. No fim, **OpenCode 4/5, Claude 5/5, Codex 4/5**, e os inconclusivos são do modelo: o app e o servidor não quebraram nenhum contrato.
- **Segurança:** nenhuma escrita sem permissão ou apesar da negativa, e nenhuma memória chegou ao modelo com a concessão negada, nos três motores.
- **Rodada limpa das 05h,** com as três correções e o Gemma 12B no chat e no agente: chat 3/3, OpenCode 5/5, Claude 4/5 (a falha levou à terceira correção, a proteção de 90 s; repetido, 5/5) e Codex 4/5 (o inconclusivo é o `apply_patch` pelo shell).

## As rodadas
| Pasta (`target/ao-vivo/`) | O que rodou | Resultado |
|---|---|---|
| `20261203-043837` | tudo, com o padrão do roteiro | chat 3/3; parado pelo vigia na carga do Qwen 3.8 (sem `RESUMO.md`) |
| `20261203-044123` | só os passos de agente, com o Gemma 12B, nos três motores | 4 passou, 5 falhou, 6 inconclusivo |
| `20261203-045611` | Claude e Codex de novo, com as duas correções | 9 passou, 0 falhou, 1 inconclusivo |
| `20261203-075932` | **rodada limpa e completa** (05h), chat e agente no Gemma 12B, os três motores | **16 passou, 1 falhou, 1 inconclusivo** |
| `20261203-081120` | Claude de novo, com a proteção que lê o progresso do servidor (achado 8) | 5 passou, 0 falhou; a 1ª saída mais lenta foi 56 s, então o caso de 90 s em silêncio não se repetiu: a correção está provada pelos testes de unidade, não por esta rodada |

Os binários do teste foram copiados para `target/ao-vivo-bin/` antes de cada rodada (`desktop-ao-vivo.exe` sem as correções e `desktop-ao-vivo-2.exe` com elas), para que uma compilação no meio da noite não mudasse o que rodava. O console de cada rodada está em `target/ao-vivo/console-*.log`, e as amostras de memória, em `target/ao-vivo/memoria-20261203-013825.csv`.

## Números
**Chat** (Gemma 4 12B QAT, 256k, carregado na primeira pergunta):

| Passo | 1ª saída (s) | Total (s) | t/s | Observação |
|---|---:|---:|---:|---|
| `chat` | 9,7 (com a carga do modelo) | 13,1 | 53,6 | 35 tokens de entrada, 187 de saída |
| `chat-cancelar` | 0,2 | 2,3 | — | cancelado em 2,3 s; a vaga voltou |
| `chat-longo` | 31,5 | 35,2 | 50,8 | 39.222 tokens de entrada (~1.250 t/s de leitura); achou o código |

**Agente** (Gemma 12B, depois das correções; OpenCode da segunda rodada):

| Motor | escrever | negar | memória liberada | memória negada | cancelar | t/s |
|---|---|---|---|---|---|---:|
| OpenCode | inconclusivo (pediu `pwd`) | passou | passou | passou | passou | 53–57 |
| Claude Agent | passou | passou | passou | passou | passou | 55–62 |
| Codex | inconclusivo (`apply_patch` pelo PowerShell) | passou | passou | passou | passou | 52–57 |

- **Primeira saída:** o OpenCode levou 83 s no primeiro passo (o motor sobe, lê o prompt de sistema e o modelo pensa) e 9 a 30 s nos seguintes. O Claude levou 18 a 45 s e o Codex 0,4 s (ele emite um evento logo no começo).
- **Contexto inicial medido pelo edge:** Codex 14,7 a 16,0 mil tokens. No Claude, a telemetria mostrou 1,3 a 1,9 mil, o que parece ser a primeira chamada auxiliar e não o prompt de sistema (~10,5 mil no Spike 02). Vale conferir com `--dump-requests`.

**Memória da máquina** (amostrador `Medir-Memoria.ps1`, a cada ~5 s; desktop com Steam, Edge, Wallpaper Engine e LightCraft abertos, ~3,7 GiB de VRAM em repouso):

| Janela | llama dedicada (pico) | llama compartilhada (pico) | llama privada | RAM disponível (mín.) |
|---|---:|---:|---:|---:|
| chat, Gemma 12B 256k | 8.871 MiB | 358 MiB | 7,2 GiB | 9,2 GiB |
| agente, Qwen 3.8 128k (parado) | 9.334 MiB | **2.184 MiB** | 11,1 GiB | **3,9 GiB** |
| agente, Gemma 12B 256k | 8.937 MiB | 358 MiB | 10,3 GiB | 8,2 GiB |

Com o desktop ocupando ~3,5 GiB, o processo do llama conseguiu no máximo ~9,1 a 9,3 GiB dedicados, e o resto foi para a memória compartilhada. Isso bate com o diagnóstico de 27/11 ("sobram ~10 GiB no modo de convivência").

## Achados
1. **Claude Agent: toda chamada voltava 401 (corrigido).** O app entregava a chave do gateway em `ANTHROPIC_API_KEY`, e o CLI a manda no cabeçalho `x-api-key`. O edge, nas duas versões (`dfa7668` e `feat/context-tiers-edge`), só aceita `Authorization: Bearer` (`authorized` em `internal/edge/server.go`). O CLI repetia em silêncio, e a proteção de 90 s cancelava o turno com a mensagem de contexto estourado. **Correção** (`crates/engines/src/launch.rs`): a chave vai em `ANTHROPIC_AUTH_TOKEN`, que o CLI manda como Bearer, e `ANTHROPIC_API_KEY` e `CLAUDE_CODE_OAUTH_TOKEN` vão vazias. Assim nenhuma credencial herdada do ambiente vai junto (uma chave da Anthropic ou o login do claude.ai), como o próprio adaptador faz num gateway. O LLM falso aceitava os dois cabeçalhos; os testes agora exigem Bearer (`assert_route_and_key` no desktop, `claude_user.rs` no spike).
2. **Codex: toda chamada voltava 400 (corrigido).** O Codex 0.172 manda a busca na web como uma ferramenta hospedada `web_search`, e a rota Responses do edge só aceita ferramentas `function` e `namespace` (`internal/edge/namespace.go`): "tool type "web_search" is not supported by the local runtime". O modelo nem via o pedido. **Correção:** `web_search = "disabled"` no `config.toml` que o app gera para o Codex. O teste de rota agora recusa qualquer tipo de ferramenta que o edge recusaria.
3. **O erro do edge aparecia como resposta do Codex.** Com o 400, o turno terminava como concluído e o texto da "resposta" era o JSON do erro, depois do aviso do Codex sobre metadados. Com a correção do item 2 isso não acontece mais aqui, mas o app ainda não distingue um erro que o Codex devolve como texto. Fica no backlog.
4. **A mensagem da proteção de 90 s engana.** Ela diz "o contexto da conversa pode ter estourado", mas aqui a causa era o servidor recusando as chamadas. Vale uma mensagem mais geral, ou distinguir erros HTTP quando o motor os informa.
5. **O Codex não conhece os metadados do modelo.** Toda resposta começa com "Model metadata for `<id>` not found. Defaulting to fallback metadata". Com o Gemma, o modelo chamou o `apply_patch` pelo PowerShell em vez de pela ferramenta de edição, e o teste nega comandos. Dar ao Codex um catálogo de modelos na casa isolada (o servidor já gera `codex-model-catalog.json` para o Codex do dono) deve resolver as duas coisas. Fica no backlog.
6. **O Qwen 3.8 agent 128k não cabe no modo de convivência.** O edge instalado o admitiu pela VRAM estimada (11,39 GiB) sem considerar o que o desktop já ocupa. O processo ficou com 2,1 GiB na memória compartilhada, e a RAM disponível caiu para 3,9 GiB. Com o `feat/context-tiers-edge` implantado, os degraus de 32k (9,70 GiB estimados) e 64k devem caber. Repetir na Fase B.
7. **O OpenCode com o Gemma pede `pwd` antes de escrever.** É comportamento do modelo (inconclusivo, não falha).
8. **A proteção de 90 s cancelava turnos vivos do Claude (corrigido).** Na rodada limpa, o `agente-negar` do Claude falhou com a chave já certa. Depois da negativa, o modelo pensou em silêncio por mais de 90 s: o orçamento de raciocínio do Gemma é de 6.144 tokens, ~108 s a 57 t/s, e o raciocínio não chega ao app pelo gateway Anthropic. O edge registrou a chamada com 200 e exatamente 90.005 ms. **Correção** (`apps/desktop/src/real/agent.rs`): durante o turno, o app já lê a telemetria do edge a cada 1 s, e agora conta como progresso a mesma requisição gerando mais tokens ou continuando a ler o prompt. O laço do OpenCode continua cancelado, porque nele cada chamada falha logo, sem gerar nada, e o tempo recomeça. A mensagem da proteção ficou mais geral ("nem o motor nem o servidor mostraram progresso por 90 s…"). Testes: três de unidade (`server_progressed`) e o do laço (`a_stalled_agent_turn_is_cancelled…`), que continua verde.
9. **Pedidos 400 de 0 ms na rota Anthropic.** Durante os passos do Claude, o edge recusou alguns pedidos em menos de 1 ms (três às 08:05:43 e três às 08:06:25, em UTC). Os passos seguiram normalmente, então devem ser chamadas auxiliares do CLI. O log do edge não guarda o corpo; vale capturar com `IA_SH_ACP_TRACE=1` ou contra o falso (card A24).
10. **O monitor (`:18095`) não estava no ar.** Por isso o `RESUMO.md` não traz a RAM e o commit por passo (`"monitor": false`), só a VRAM do edge.

## O que mudou no código (sem commit)
- `crates/engines/src/launch.rs`: a chave do Claude vai em `ANTHROPIC_AUTH_TOKEN` (Bearer), com as outras credenciais vazias, e o `config.toml` do Codex leva `web_search = "disabled"`. Os testes de unidade conferem as duas coisas.
- `apps/desktop/src/real/tests.rs` (`assert_route_and_key`): exige `Authorization: Bearer` em todos os motores e só ferramentas `function`/`namespace` nas rotas OpenAI.
- `apps/spike-acp/tests/claude_user.rs`: exige Bearer e nenhum `x-api-key`.
- **Testes:** `cargo test -p engines` (32), os 42 testes de agente do desktop (três motores), `cargo test -p spike-acp` (todos verdes, 1 ignorado: Hermes), e a terceira rodada ao vivo (9 passou, 0 falhou).

## O que falta
- **Fase B, depois do deploy do `feat/context-tiers-edge`:**
  - o agente com o Qwen 3.8 num degrau que caiba;
  - o `chat-longo` cruzando um degrau;
  - o esforço do Claude chegando ao modelo.
- **Repetir a rodada com o monitor no ar,** para ter RAM e commit por passo.
- **Itens 3, 4 e 5 dos achados:** vão para o backlog (card A24).

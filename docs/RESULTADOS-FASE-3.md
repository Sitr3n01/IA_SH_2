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

---

# Noite 1 da fase 3 (07/12/2026)

Rodada de `scripts/noite-fase3.ps1 -Noite 1 -Iniciar -Ate 08:30 -SemExigirCommit`, com o "start" do dono ("pode rodar até as 9 h, o PC está liberado, permissão total"). Operada por um agente. Resultados em `C:\IA\tmp\noite-fase3-20261207-034232\`.

## Cabeçalho
- **Horário:** começou às 03:42 e parou às 04:15. Duas tentativas antes, às 03:38 e às 03:41, pararam em defeitos do script (achado 3). O `-Ate` era 08:30.
- **Servidor:** `v2-canary-20261204.1`, commit `fc23428`, conferido pelo release e pelo `/status`. **Estava desligado** desde o deploy de 04/12: as tarefas agendadas não têm gatilho, e o `cia-edge.jsonl` não tinha linha desde 04/12 00:58. O agente subiu o roteador e o edge às 03:41 com `Start-ScheduledTask`, como o app faz, sem carregar modelo. O script subiu o `cia-monitor` sem janela.
- **App:** commit `8acac36`, mais mudanças sem commit só de interface (traduções do Llama Chat, CSS/JS): por isso o `-SemExigirCommit`. Binário do teste compilado às 03:37.
- **Máquina:** o Edge estava aberto em segundo plano (sem janela) e foi encerrado. A VRAM em repouso ficou em 2.289 a 2.650 MiB. O teste rápido da aceleração de hardware (manual, do dono) não foi feito.
- **O que rodou:** só o `ao-vivo-gemma` mediu algo. Os passos do Qwen 4 e da visão falharam na carga porque o runtime b12973 não enxerga a GPU (achado 1). O agente parou a noite à mão às 04:15, no começo do `contratos-qwen4`, para não gastar os passos seguintes com o mesmo erro.

## Quadro da noite
O `RESUMO-DA-NOITE.md` não foi gravado, porque a noite foi parada à mão. O quadro abaixo vem do `noite.log`.

| Passo | Estado | Min | Nota |
|---|---|---:|---|
| s0-verificacao | ok | 0 | servidor, máquina e ferramentas conferidos |
| ao-vivo-gemma | **ok** | 15 | 25 passou, 0 falhou, 3 inconclusivo (estimado: 100 min) |
| s13 | falhou | 15 | 14 min esperando o edge soltar o Gemma (TTL); depois o llama b12973 saiu na carga: `invalid device: ROCm0` |
| kit-fumaca | "ok" (**errado**) | 2 | as 4 cargas (q1 e q3, com e sem MTP) saíram com `rc=1`, pelo mesmo erro; o script não percebeu (achado 3) |
| visao | falhou | 0 | Qwen 4 e Gemma: o llama b12973 saiu na carga, pelo mesmo erro |
| contratos-qwen4 | parado | 0 | parado à mão (usaria o mesmo runtime) |
| ao-vivo-qwen4 | não rodou | — | o edge carregaria o Qwen 4 no mesmo runtime |
| kit-longo-a | não rodou | — | idem |

## O que destrava o 1.0: o `ao-vivo-gemma`
Gemma 4 12B QAT no chat e no agente, os três motores, servidor `fc23428` com degraus e o monitor no ar. **Nenhuma falha, nenhuma falha de segurança.** Detalhes em `ao-vivo-gemma\RESUMO.md` e `resultados.jsonl`.

| Passo | OpenCode | Claude | Codex |
|---|---|---|---|
| agente-escrever | passou | passou | inconclusivo: o modelo não tentou escrever |
| agente-negar | passou | passou | passou |
| agente-planejar | passou (não escreveu) | passou | passou |
| agente-aceitar-edicoes | passou | passou | inconclusivo: o modelo não tentou escrever (esperado no Codex) |
| memoria-liberar | passou | passou | passou |
| memoria-negar | passou | passou | passou |
| agente-cancelar | passou | passou | passou |
| agente-projeto | passou (arquivo na pasta do projeto) | passou | inconclusivo: o modelo não tentou escrever |

**Chat:**

| Passo | Veredito | 1ª saída (s) | Total (s) | t/s | Degrau | Observação |
|---|---|---:|---:|---:|---|---|
| chat | passou | 19,6 | 22,5 | 60,1 | 32k | com a carga; linha de estado `loading` por 17 s (até 67%), depois `reading` |
| chat-cancelar | passou | 0,2 | 2,2 | — | 32k | a vaga voltou |
| chat-longo | passou | 36,4 | 39,9 | 54,9 | **256k** | cruzou do 32k para o 256k; `loading` 5 s, `reading` 28 s |
| chat-recusa | passou | — | 0,0 | — | — | recusa em 11 ms com o texto do edge; **`tentar_com` veio nulo** (achado 2) |

- **Velocidade do agente:** 58 a 72 t/s. Primeira saída de 5 a 106 s (o `agente-projeto` do Claude levou 106 s).
- **VRAM:** o llama ficou com 9,3 GiB dedicados no 32k e 10,9 GiB no 256k. A compartilhada ficou entre 1,0 e 1,2 GiB, a mesma do repouso. O modelo sozinho ocupou 8.871 MiB.
- **Linha de estado:** apareceram `loading` e `reading`. `thinking` não apareceu em nenhum passo de chat.
- **Os inconclusivos do Codex** são do modelo: nos três, o Gemma respondeu sem chamar a ferramenta de escrita.

## Visão
**Não medida.** O passo usava o llama-server b12973 nos dois modelos, e o b12973 não carrega (achado 1). Às 04:30 ficou pronta uma alternativa só com o Gemma, mas ela não rodou: a checagem automática de segurança do ambiente do agente parou de responder (não foi uma recusa). Na manhã de 07/12, os passos `visao` e `s13` foram refeitos para medir cada modelo com o comando do roteador; veja "Preparação para a próxima noite". A pasta `extra-gemma\` da noite ficou obsoleta.

## Qwen 4
Não carrega em nenhum runtime da máquina. Os contratos, o agente e o contexto longo ficam todos para depois do achado 1.

## A24 e S13
- **A24.3 (metadados do Codex):** a mensagem "Model metadata … not found" não apareceu.
- **A24.4 (peso do prompt do Claude):** no `agente-escrever`, o contexto inicial foi de 3.146 tokens e o final de 13.220. Em 03/12 tinham sido 1.694 e 14.263. O inicial continua sendo a chamada auxiliar; o prompt de sistema com as ferramentas pesa perto de 13 mil tokens.
- **A24.5 (4xx do edge):** houve seis `400 /v1/messages` em 0–1 ms, em duas rajadas de três (03:49:30 e 03:49:56, nos passos do Claude). Houve também **seis `404 /v1/responses` em 2 ms** (de 03:53 a 03:57, nos passos do Codex), o que é novo: em 03/12 eram dois 400. Lista em `ao-vivo-gemma\edge-4xx.json`.
  - **Os 404 do Codex estão explicados** (investigado na manhã de 07/12, contra o `mock-llm`, sem GPU). O adaptador `codex-acp` gera o título da sessão com um modelo fixo, `TITLE_MODEL = "gpt-5.6-luna"` (`.tools\node_modules\@agentclientprotocol\codex-acp\dist\index.js`, `TitleGenerator`), uma vez por sessão nova. O edge não conhece esse modelo e devolve 404 `model_not_found` (`internal/edge/server.go:505`). O teste do app não via, porque o `model_requests` descarta a chamada do título.
  - **Os 400 do Claude seguem sem causa.** Contra o `mock-llm`, as chamadas do Claude usam o modelo configurado; a do título vem só com texto e um `output_config.format` (json_schema), que o conversor do edge não recusa. A causa provável está nas regras do conversor Anthropic (`anthropicInvalid`), mas sem o motivo no log não dá para saber qual.
- **S13:** sem resposta (o probe não carregou). O passo foi refeito para medir também o Gemma.

## Decisões para o dono
1. **O runtime do Qwen 4 (decisão nova, bloqueia o resto).** O b12973 oficial não serve. Os caminhos, todos com download ou build:
   - a mix HIP da Unsloth ≥ b12969, que o plano do servidor já lista como "candidato com ressalva";
   - um build próprio do llama.cpp ≥ b12969 com HIP, que pede o toolchain ROCm local;
   - o zip Vulkan oficial ≥ b12969 (~39 MB, com atestação; o plano adaptativo o compara com o HIP).

   Pôr no b12973 as bibliotecas hipBLAS/rocBLAS de outro ROCm não seria representativo e não foi feito.
2. **O agente padrão:** não dá para decidir sem o Qwen 4. O Gemma 12B QAT passou de novo nos três motores, sem falha e sem transbordo, e segue como o padrão.
3. **O runtime único (noite 2):** o b12973, como está, não carrega nada. A noite 2 inteira depende do achado 1.
4. **A visão:** a do Gemma pode ser medida já na próxima noite (o passo `visao` refeito). A do Qwen 4 depende do runtime novo.
5. **O servidor:** ele estava desligado e foi ligado para o teste (achado 5). Na manhã de 07/12 o dono decidiu deixá-lo ligado.

## Achados
1. **O runtime b12973 (ROCm 10.0 oficial) não enxerga a GPU.** O `ggml-hip.dll` importa o `hipblas.dll`, que não está na pasta do runtime nem no sistema. O backend HIP não carrega, e o `llama-server --list-devices` mostra "(none)" com qualquer `HIP_VISIBLE_DEVICES`; com `--device ROCm0`, ele sai com "invalid device". O HIP em si vê as duas GPUs (`hipGetDeviceCount` = 2). O b12728 tem o mesmo defeito, e o plano adaptativo do servidor já o registrava: "zip sem rocBLAS/hipBLASLt (#33039, ainda aberta)", "Bloqueado até a #33039 fechar". Mesmo assim, o b12973 entrou no manifesto como o runtime do Qwen 4 (`amd-rocm-b12973`). O b10549 (ROCm 7.14) e as mix gfx120X enxergam a placa, mas são anteriores ao b12969. **O edge também não carregaria o Qwen 4.** Vai para o backlog do servidor.
2. **"Tentar com" vazio na recusa (hipótese).** O app só oferece o degrau quando o `/status` traz `capacity.tier` no modelo (`apps/desktop/src/real/server.rs:172-184`). O edge só preenche o `tier` quando o teto do modelo não cabe e ele cai para um degrau menor (`statusCapacity` em `internal/edge/capacity.go:202-213`). Quando o teto não experimental cabe, o veredito é do modelo inteiro, com `tier` vazio. Aqui o 1M (experimental) não cabia, o 512k provavelmente cabia, e o app ficou sem o que oferecer. Não foi conferido no `/status` ao vivo. A correção está em "Correções propostas", item 2.
3. **Defeitos do `scripts/noite-fase3.ps1` na primeira noite real** (antes ele só tinha rodado em `-Simular`, que não passa por esses caminhos). Os três primeiros vêm do modo estrito do PowerShell 5.1 e foram corrigidos (commit `1fee70d`):
   - `(Get-LlamaProcessos).Count` quebrava sem llama rodando, porque a lista vazia vira `$null`. Isso derrubou a verificação inicial às 03:38. Agora é `@(...)`, nos três lugares.
   - `Resumo-AoVivo` lia `$linhas.Count` sem `@()`. No modo estrito do 5.1, até uma lista de um item só perde o `.Count`, e o resumo quebraria depois de 100 min de teste. A leitura dos 4xx do edge também ficou tolerante a linha sem `time`. Conferido contra os resultados de 03/12.
   - O `-Ate` lia `$s.ComAte`, uma chave que só existe em dois passos. Isso derrubou a noite às 03:41. Agora usa `ContainsKey`. Conferido com `-Simular -Ate`.
   - O `kit-fumaca` saía "ok" quando todas as cargas falhavam, porque o kit escreve `RODADA_CONCLUIDA` e não `NADA_CARREGOU`. Corrigido na manhã de 07/12 (veja "Preparação para a próxima noite").
4. **O OpenCode tenta gravar pelo cliente.** Depois da permissão, ele chama `fs/write_text_file`; o app responde "Method not found", e o OpenCode grava sozinho. O passo passa. O app não anuncia `fs` no `initialize`: as capacidades padrão do ACP são `false` (`agent-client-protocol-schema` 1.22, `FileSystemCapabilities`). Quem erra é o OpenCode, que chama o método assim mesmo. Não há o que corrigir no app.
5. **As tarefas do servidor não têm gatilho.** O servidor só sobe pelo app ou pela bandeja. A noite pressupunha o servidor no ar, e o guia do operador não cobria o caso.

## Correções propostas
Por ordem de impacto. Os itens 2, 3 e 5 foram feitos em 07/12 (veja "Correções feitas"); os outros esperam o dono.

1. **O runtime do Qwen 4 (bloqueia toda a parte do Qwen 4; decisão do dono, com download).**
   - **Proposta:** primeiro, ver se já saiu uma mix HIP da Unsloth ≥ b12969. Ela mantém o caminho HIP que o servidor já qualificou com a b12676-mix (mesmo `--device ROCm0` e `HIP_VISIBLE_DEVICES=1`) e traz as bibliotecas ROCm junto. Se ainda não saiu, o zip Vulkan oficial ≥ b12969 (~40 MB, com atestação do GitHub) destrava as medidas já. Ele pede `--device Vulkan0` e uma comparação de velocidade com o HIP. O build próprio fica como terceira opção, porque exige o toolchain ROCm. Não recomendo pôr bibliotecas de outro ROCm no b12973.
   - **Depois da escolha:**
     - no servidor (deploy do dono): o runtime novo no manifesto e o Qwen 4 apontando para ele;
     - no kit: o caminho em `C:\IA\tmp\qwen4-contexto\comum.py` (`RUNTIMES`);
     - no script: o `$RuntimeB12973` do `noite-fase3.ps1`.

     A verificação inicial da noite confere a GPU antes de qualquer passo.
   - **No backlog do servidor:** o deploy deveria rodar `llama-server --list-devices` em cada runtime do manifesto e recusar um sem GPU. Isso teria pegado o problema em 04/12.
   - **Andamento (07/12, com o OK do dono):** já havia mix ≥ b12969. A `b13042-mix-4eb7550` (`app-b13042-mix-4eb7550-windows-x64-rocm-gfx120X.zip`, 520.135.464 bytes, SHA-256 `b615af6e…3e01b`, igual ao publicado) foi baixada para `C:\IA\runtimes\llama.cpp\b13042-mix-4eb7550-rocm-gfx120X`.
     - **O pacote:** traz `hipblas.dll`, `rocblas.dll` e as bibliotecas `rocblas` e `hipblaslt`, e lista a RX 9070 XT no `--list-devices`. Aceita todas as opções do kit e do roteador para o Qwen 4. A procedência está no `PROVENANCE.json` da pasta.
     - **O kit:** passou a usar a mix (`comum.QWEN4_RUNTIME`, que a noite pode trocar por `QWEN4_RUNTIME_DIR`). Uma cópia dos arquivos antigos ficou na área temporária da sessão.
     - **O script:** ganhou o `-RuntimeQwen4`. Quando o runtime do manifesto não enxerga a GPU, a noite mede o Qwen 4 nele fora do edge: o kit, os contratos (com uma cópia do manifesto na pasta da noite, que o `-DryRun` do script de contratos aceitou) e as sondas da visão e do S13.
     - **Falta:** o deploy do dono, com a mix no manifesto. Até lá, o `ao-vivo-qwen4`, que passa pelo edge, sai da noite.
2. **"Tentar com" vazio (app, sem deploy).**
   - **Proposta:** em `refusal()` (`apps/desktop/src/real/server.rs:172`), quando o `/status` diz que o modelo está disponível mas não traz `capacity.tier`, usar o `context.auto_ceiling` do perfil do modelo. Ele já vem no `/v1/models` (`CiaContext::auto_ceiling`, "o maior degrau não experimental que a admissão aceita agora") e é descartado se for o degrau já tentado.
   - **Teste com o `mock-llm`:** um status com o modelo disponível e sem `tier`, e um perfil com `auto_ceiling = "512k"`, devem dar "Tentar com 512k".
   - **Complemento no servidor (opcional):** o `statusCapacity` sempre nomear o degrau do veredito.
3. **Os 404 do Codex (app).**
   - **Proposta:** logo depois do `session/new` do Codex, o app manda o título da conversa pelo `session/set_title`. É o método padrão, ainda instável, do ACP: o `codex-acp` anuncia `sessionCapabilities.title`, e no Rust ele fica atrás da feature `unstable_session_set_title` do `agent-client-protocol-schema`. Isso marca o título como explícito, e o `TitleGenerator` nunca chama o `gpt-5.6-luna`; o app já é o dono do título. O `_session/rename` do adaptador faz o mesmo, mas exige negociar a extensão AIR no `initialize`.
   - **Teste:** o `assert_route_and_key` (`apps/desktop/src/real/tests.rs`) passa a exigir o modelo configurado em todo pedido gravado no `mock-llm`, inclusive no do título. O diagnóstico de hoje mostrou que esse teste pegaria o `gpt-5.6-luna`, e ele avisa também se uma versão nova do adaptador mudar o modelo fixo.
4. **Os 400 do Claude (servidor e app).**
   - **Para fechar o A24.5:** o edge registrar um código curto do motivo de cada 4xx no `cia-edge.jsonl`. Já estava pedido na seção 5 do `NOITE-FASE3.md`.
   - **Enquanto isso, sem GPU:** gravar os pedidos do Claude no `mock-llm`, com o mesmo diagnóstico de hoje, e passar cada um pelo conversor Anthropic do edge num teste do servidor. O pedido recusado aparece.
5. **O script da noite (feito, commit `1fee70d`).** Veja a próxima seção.
6. **O OpenCode chamando `fs/write_text_file`:** nada a mudar no app (achado 4). Se o dono quiser, vira um aviso para o OpenCode.

## Correções feitas (07/12, com o OK do dono)
Todas no commit `1fee70d` e conferidas só contra o `mock-llm`; a rodada real fica para a próxima noite.
- **"Tentar com" (item 2):**
  - **O que mudou:** quando o `/status` diz que o modelo cabe e não nomeia o degrau, o `refusal()` (`apps/desktop/src/real/server.rs`) oferece o `auto_ceiling` do perfil. O degrau já tentado continua de fora. Isso vale para o chat do app, o agente e o Llama Chat, que usam o mesmo `refusal()`.
  - **No `mock-llm`, só acrescentando:** `set_capacity_ceiling_fits`, o status "o teto cabe, sem degrau".
  - **Testes novos em `tests_qwen4.rs`:** o caso da noite (o 1M recusado oferece "Tentar com 512k"), e o teto já recusado, que não é oferecido de novo.
- **404 do Codex (item 3):**
  - **No `engines`:** liga a feature `unstable_session_set_title` do `agent-client-protocol`, e o `SessionConfig` ganhou `title`. Logo depois do `session/new`, quando o motor anuncia `sessionCapabilities.title`, a sessão manda `session/set_title`. Um erro aí não fecha a sessão, e o título guardado fica em `SessionInfo::title_applied`.
  - **No app:** o título é a primeira linha da mensagem que abre a sessão (`agent::session_title`, até 60 caracteres).
  - **Testes:** o `assert_route_and_key` exige o modelo da sessão em todo pedido gravado no falso; antes da correção, ele falhou com `gpt-5.6-luna` no Codex. O teste de sessão confere que o Codex e o Claude guardam o título e não pedem outro ao modelo.
  - **De quebra:** o Claude também anuncia a capacidade, então deixa de gastar uma inferência por sessão nova para gerar o título.
- **Conferência:**
  - `cargo fmt --all --check` limpo;
  - `cargo clippy --workspace --all-targets -- -D warnings` sem aviso;
  - `cargo test --workspace` todo verde: no desktop, 241 passaram e 2 ficaram ignorados de propósito (o teste ao vivo e a prévia do Llama Chat); os testes dos motores reais (`spike-acp`) rodaram sem pular nenhum.

  O binário do teste em `target\noite` já foi recompilado com as correções.

## Preparação para a próxima noite (manhã de 07/12)
**Mudanças no `scripts/noite-fase3.ps1`,** todas no commit `1fee70d` (a ligação com a mix, o `-RuntimeQwen4`, veio no commit seguinte):
- **Runtime sem GPU:** a verificação inicial lista os dispositivos (`--list-devices`, sem carregar modelo) de cada runtime que os passos escolhidos usam. São eles o do Gemma e o do Qwen 4 (tirados do roteador), o do kit e o do b12973. Um runtime sem GPU tira da noite só os passos dele, como `pulado (runtime sem GPU)`, com o motivo. Antes da mix, isso deixava de fora `kit-*`, `contratos-qwen4`, `ao-vivo-qwen4` e `b12973`; com ela, só o `ao-vivo-qwen4` e o `b12973`.
- **Edge fora do ar:** quando algum passo escolhido fala com o edge, a verificação falha logo, dizendo como ligar o servidor.
- **`visao` e `s13` refeitos:** cada modelo sobe com o comando do roteador (`llama-swap.canary.yaml`, degrau 32k): o Gemma no runtime de produção (build Unsloth b10225), o Qwen 4 no do manifesto.
  - A visão roda com o projetor na GPU e depois na CPU (`--no-mmproj-offload`), que é a decisão do S15.
  - Um modelo que não carrega fica registrado com o motivo do log do llama, e o outro segue.
  - O S13 grava um resultado por modelo.
  - O passo só falha se nenhum modelo carregar.
- **Kit:** o `kit-fumaca` (e os outros passos do kit) falha quando nenhuma etapa desta rodada termina bem; o transbordo continua sendo resultado. Só as linhas da rodada contam, não as das noites anteriores.
- **Estimativas e passos:** `ao-vivo-gemma` passou a ser estimado em 35 min, para o `-Ate` (o prazo de segurança segue em 100), e o `s13` em 20. O `ao-vivo-qwen4` passou a incluir `agente-planejar` e `agente-aceitar-edicoes`.
- **Conferido sem GPU:**
  - as funções novas, extraídas do script e rodadas no modo estrito do 5.1 com imitações: cinco casos do kit, o S13 com um modelo bom e um quebrado, e a verificação com o edge fora e o b12973 sem GPU;
  - a checagem de runtime de verdade (Gemma com GPU, b12973 sem);
  - a sonda de visão a seco, com o comando de cada modelo igual ao do roteador;
  - `-Simular` das duas noites e a prévia.

**O que dá para rodar** (atualizado depois do download da mix, 07/12):
- **A próxima noite:**
  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\noite-fase3.ps1 -Noite 1 -Iniciar -Ate 08:30
  ```
  Roda a noite 1 sem o `ao-vivo-qwen4`, que espera o deploy: uns 301 min (~5 h), mais as esperas do edge.
  - o `ao-vivo-gemma` confere no servidor real o "Tentar com" e o fim dos 404 do Codex;
  - o Qwen 4 é medido na mix: fumaça, visão, S13, contratos e o começo do contexto longo.
- **Depois do deploy com a mix no manifesto:** entra o `ao-vivo-qwen4`, e a noite 2 (o resto do contexto longo, a divisão dos experts e a qualidade).

**Antes de rodar:** compilar o binário do teste se o último commit for mais novo que ele (guia do operador, seção 2, item 3), e o servidor no ar.

## O que mudou
- `scripts/noite-fase3.ps1`: as correções do achado 3 (de madrugada) e a preparação acima (de manhã), no commit `1fee70d`; a ligação com a mix veio no commit seguinte.
- **Código das correções 2 e 3 (commit `1fee70d`):**
  - `apps/desktop/src/real/{server.rs,agent.rs,tests.rs,tests_qwen4.rs}`;
  - `crates/engines/{Cargo.toml,src/session.rs,src/acp.rs}`;
  - `crates/mock-llm/src/lib.rs` (só acrescenta);
  - `apps/spike-acp/tests/common/mod.rs` (o campo novo do `SessionConfig`).
- `apps/desktop/src/real/tests.rs`: recebeu um diagnóstico temporário (imprimir os pedidos gravados no `mock-llm`) e voltou ao original; o `git diff` não mostra nada.
- **Servidor:** ligado pelo agente às 03:41 (tarefas `CIA Local AI v2 Canary Router` e `Edge`); o `cia-monitor` foi subido pelo script. Ficam ligados, por decisão do dono.
- **Edge (navegador):** encerrado; estava só em segundo plano.

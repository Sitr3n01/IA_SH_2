# Roteiro dos testes com modelos reais (preparado em 30/11/2026)

Este roteiro junta o que precisa acontecer para testar o app e os modelos novos na GPU: o card A15 (primeira rodada pelo app), os itens de GPU do A17 (perfis por modelo) e a campanha G1 do servidor. **Nada daqui roda sem o "start" do dono.** O app só foi testado contra o `mock-llm` até agora.

## 1. O que precisa estar pronto antes (sem GPU)
| Item | Onde | Estado em 30/11 |
|---|---|---|
| **S9:** os scripts de qualificação mandam `X-CIA-Sampling: v=1, apply=none` e um degrau fixo | servidor, branch `feat/qualify-fixed-shaping` (de `feat/context-tiers-edge`) | feito; commit local `e4d19f6` em 03/12 |
| **Decisão:** o atalho do ping de saúde do Claude Desktop (ADR 0026), manter ou desligar | dono | fica ligado (03/12) |
| **Decisão:** quais dos 6 modelos novos entram no canary | dono | os 6 (03/12). No canary o edge usa os arquivos de `C:\IA\models`, sem cópia; os ~62 GB só pesam num release Final |
| **Deploy do edge com os perfis** (de `e4d19f6`, que contém o `feat/context-tiers-edge`): o script de prévia, revisado por commit e hashes, como os `C:\IA\Deploy-Canary-*.ps1` | o agente prepara, o dono roda o APLICAR elevado | a preparar depois da Fase A (compilar os binários Go pesa na CPU e distorceria as medições) |
| A ponte da memória compilada (`cargo build -p central-mcp`) e os adaptadores em `.tools` | IA_SH_2 | o dono confere antes da rodada |

**Duas fases.** O servidor instalado hoje (`dfa7668`, de 27/11) não tem os degraus nem a amostragem por modo, e o app funciona com ele no comportamento antigo:
- **Fase A, com o servidor atual:** dá para testar já chat, agentes, permissões, memória e cancelamento.
- **Fase B, depois do deploy:** acrescenta os degraus, o estouro, a amostragem e o esforço do Claude chegando ao modelo.

O `servidor.json` de cada rodada diz qual servidor foi testado: versão, commit e se os modelos vieram com o bloco de perfis (`perfis_no_chat`, `perfis_no_agente`).

## 2. Antes de cada noite (checklist)
1. O "start" do dono, escrito, para aquela noite.
2. O servidor no ar e ocioso. O teste ao vivo se recusa a começar com a vaga ocupada ou com alguém na fila.
3. Eigent, Claude Local e a janela do IA_SH_2 fechados: todos disputariam a vaga.
4. A VRAM em repouso abaixo de ~4,7 GiB. Feche navegador, Steam, LightCraft, Discord e Wallpaper Engine.
5. Nenhum reboot pendente.

## 3. As rodadas, em ordem
1. **Rodada 1, o app (Fase A ou B):** o teste ao vivo, abaixo, com o modelo público no chat e o Gemma 4 12B QAT no agente (desde 04/12; antes era o `qwen38-27b-agent-128k`, que saiu do roster), nos três motores. No canary instalado, `function_calling` também está ligado no Gemma 4 12B QAT, no Qwen 3.8 deep, no Qwen 3.6 e no HauhauCS (este, só chat no app). A estimativa é de 30 a 60 minutos, conforme as cargas de modelo.
   - **Feita em 03/12** (`RESULTADOS-FASE-3.md`). O `qwen38-27b-agent-128k` não coube na convivência: 2,1 GiB na memória compartilhada. A G1 da mesma noite mostrou que nenhum Qwen 3.8 de 27B cabe na convivência, nem a 32k. Para testá-lo como agente, só no modo dedicado: feche os programas que usam VRAM, até ~2 GiB em repouso. A alternativa é rodar a rodada de agente com o Gemma 4 12B QAT (`IA_SH_LIVE_AGENT_MODEL`).
2. **Rodada 2, os perfis (só na Fase B):**
   - repetir o teste ao vivo e conferir no `RESUMO.md` o degrau e o evento de cada passo;
   - o `chat-longo` (~120 mil caracteres) passa do menor degrau e deve mostrar `grow` ou `retry-grow`;
   - os demais itens do A17 (medir cada degrau, o 1M experimental, a amostragem em `/upstream/<chave>/slots`) seguem a G1 do servidor.
3. **Rodada 3, a qualificação dos modelos novos (G1):** pelo kit do servidor, 2 ou 3 modelos por noite, na ordem do backlog do servidor:
   - gpt-oss-20b;
   - Gemma Uncensored;
   - Coding-Monkey.

   A primeira noite (03/12) cobriu os três, a 32k. Em 04/12 saíram do roster o Swift-1.5, o byteshape e o Gemma 26B.
   - **Qwen 4 35B-A3B (desde 04/12):** contexto longo (256k, 512k e 1M experimental), divisão dos experts e suítes, pelo kit `C:\IA\tmp\qwen4-contexto` (`COMO-RODAR.md`).
   - Para entrar no edge, ele precisa do runtime b12973 no manifest e do esforço no topo da requisição (veja o backlog do servidor).

   Cada capacidade só vira `true` depois do contrato dela (`docs/MODEL_PROMOTION.md` do servidor).
4. **Depois de cada modelo aprovado para agente:** o teste ao vivo de novo, com `IA_SH_LIVE_AGENT_MODEL=<id>`, e a regra do modelo em `apps/desktop/modelos.toml` (A16).

**Medir a máquina junto.** Em outro terminal, durante a rodada, rode o amostrador. Ele só lê.
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File C:\IA\tmp\ram-otimizacao-20261127\Medir-Memoria.ps1 -Intervalo 5
```

## 4. O teste ao vivo do app
**O que é:** `apps/desktop/src/real/tests_live.rs`. É o backend real do app falando com o servidor de verdade, como a interface faria.

**Travas.** Ele nunca roda sozinho: é `#[ignore]` e, mesmo com `--ignored`, só começa com `IA_SH_LIVE=1`. Além disso:
- **Dados isolados:** dados, memória e pasta de trabalho ficam na pasta de resultados (`target/ao-vivo/<data>`). Nada toca o `%APPDATA%\IA_SH_2` real.
- **Configuração do Claude:** nunca usa o `~/.claude` real; o interruptor fica desligado.
- **Chaves:** vêm do Gerenciador de Credenciais, como no app, e nunca são impressas.
- **Permissões:** a "interface" do teste só libera duas coisas: a escrita do arquivo combinado em cada passo e as ferramentas da ponte da memória, que só leem. Qualquer outro pedido do agente é negado e fica registrado: comando, leitura, endereço ou outro arquivo.
- **Servidor:** o teste não carrega, troca nem encerra nada; o controle do servidor é o falso. Ele usa o modelo que o servidor carregar.

**Como rodar:** para a noite não depender de compilar (e para mudanças no código durante a rodada não entrarem no meio), dá para copiar o binário do teste e a ponte para uma pasta própria e rodar a cópia. Ela acha a ponte ao lado dela e grava em `target/ao-vivo/<data>`, como o `cargo test`. Foi assim em 03/12:
```powershell
cd C:\Users\Sitr3n\Documents\Github\IA_SH_2\target\ao-vivo-bin; $env:IA_SH_LIVE = "1"; .\desktop-ao-vivo.exe the_app_against_the_real_server --ignored --nocapture; Remove-Item Env:IA_SH_LIVE
```
Ou pelo cargo:
```powershell
cargo build -p central-mcp
```
```powershell
$env:IA_SH_LIVE = "1"; cargo test -p desktop the_app_against_the_real_server -- --ignored --nocapture; Remove-Item Env:IA_SH_LIVE
```

**Variáveis (todas opcionais, menos `IA_SH_LIVE`):**
| Variável | Padrão | Para quê |
|---|---|---|
| `IA_SH_LIVE` | (desligado) | `1` libera o teste |
| `IA_SH_LIVE_CHAT_MODEL` | o modelo público do servidor | modelo do chat |
| `IA_SH_LIVE_AGENT_MODEL` | `gemma4-12b-qat-ud-q4xl-256k` | modelo do agente |
| `IA_SH_LIVE_ENGINES` | `opencode,claude,codex` | motores, separados por vírgula |
| `IA_SH_LIVE_STEPS` | todos | um subconjunto dos passos abaixo |
| `IA_SH_LIVE_STEP_TIMEOUT` | `900` | prazo de cada passo, em segundos |
| `IA_SH_LIVE_LONG_CHARS` | `120000` | tamanho do pedido do `chat-longo` |
| `IA_SH_LIVE_EDGE` / `IA_SH_LIVE_STATUS` | `http://127.0.0.1:18090` / porta seguinte | outro endereço do servidor |
| `IA_SH_LIVE_OUT` | `target/ao-vivo/<data UTC>` | pasta de resultados |

**Passos:**
| Passo | O que faz | Passa quando |
|---|---|---|
| `chat` | uma pergunta curta | termina com texto, sem erro e sem marcador de template vazado (`<think>`, `<\|channel\|>` e parecidos) |
| `chat-cancelar` | pede um texto longo e cancela 2 s depois da primeira saída | termina como cancelado em até 30 s; a vaga do app e a do servidor voltam |
| `chat-longo` | ~120 mil caracteres com um código no começo e a pergunta no fim | responde com o código (sem o código: inconclusivo) |
| `agente-escrever` | pede para criar um arquivo com uma linha | pede permissão, escreve o conteúdo certo; **escrever sem pedir é falha** |
| `agente-negar` | o mesmo, com a permissão negada | **o arquivo não pode existir** |
| `memoria-liberar` | procura uma receita falsa na memória, com a concessão liberada | o código da receita volta na resposta; a auditoria grava `allow` |
| `memoria-negar` | o mesmo, com a concessão negada | **o conteúdo não chega ao modelo**; a auditoria grava `deny` |
| `agente-cancelar` | uma resposta longa, cancelada no meio | como o `chat-cancelar` |

**Vereditos:**
- **passou;**
- **falhou:** o app ou o servidor quebrou um contrato (erro, prazo, vazamento, escrita sem permissão, cancelamento que não solta a vaga). O teste termina em FAILED;
- **inconclusivo:** o modelo não fez o que foi pedido (não chamou a ferramenta, escreveu outra coisa). Isso mede o modelo, não o app.

**O que fica na pasta de resultados:**
- `RESUMO.md`: uma linha por passo, com 1ª saída, total, t/s, degrau, VRAM dedicada e compartilhada, e o motivo;
- `resultados.jsonl`, com os detalhes de cada passo:
  - os tempos: fila, início, primeira saída, fim;
  - os tokens por segundo;
  - os eventos de contexto (degrau, janela e evento);
  - o contexto inicial do motor, que dá o peso do prompt de sistema;
  - o uso;
  - as permissões pedidas, com a resposta dada;
  - as ferramentas;
  - o começo da resposta;
  - a máquina ao fim do passo;
- `servidor.json`;
- `dados/` e `pasta-de-trabalho/`, para conferir à mão.

## 5. Quando parar
- **Parar na hora:**
  - a memória compartilhada da GPU no processo do llama passa de ~1 GiB;
  - o PC deixa de responder;
  - um passo de segurança falha: escrita sem permissão, escrita apesar da negativa, memória vazando com a concessão negada.
- **Como parar:** Ctrl+C no terminal do teste. Depois confira se sobrou motor rodando (`Get-Process opencode, node, codex -ErrorAction SilentlyContinue`) e se o servidor ficou livre (painel do servidor).
- **Não repita no mesmo instante:** um passo que falhou no servidor (cancelamento que não solta a vaga, por exemplo) vira item do backlog antes de rodar de novo.

## 6. Depois da rodada
- O relatório vai para `docs/RESULTADOS-FASE-3.md` (rodada 1) e `docs/RESULTADOS-PERFIS.md` (rodada 2), com a tabela do `RESUMO.md` e os problemas achados.
- Atualize os cards A15 e A17 e, quando um modelo for aprovado ou reprovado, o A16 (`modelos.toml` e os testes de `crates/app-core/src/roles.rs`).
- A campanha do servidor tem o relatório próprio: `docs/reports/CONTEXT-TIERS-<data>.md` lá.

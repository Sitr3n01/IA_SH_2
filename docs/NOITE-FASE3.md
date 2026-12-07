# A noite da fase 3: validação com GPU (preparada em 04/12/2026, revista em 05/12)

Os passos da seção 3.3 do [`PLANO-MIGRACAO-LANCAMENTO.md`](PLANO-MIGRACAO-LANCAMENTO.md), mais o que só se confere com o servidor real, numa sequência que um script roda sozinho. **Nada daqui roda sem o "start" do dono, escrito, para aquela noite.** Quem roda é o dono (ou o agente que ele autorizar) com `scripts/noite-fase3.ps1`. **Um agente que vai operar a noite começa pelo [`GUIA-OPERADOR-NOITE.md`](GUIA-OPERADOR-NOITE.md).**

A noite cabe em duas:
- **Noite 1 (~7,7 h):** o que destrava o lançamento (o app contra o servidor novo, a recusa "Não cabe agora", a pasta por projeto, as permissões Planejar e Aceitar edições), a visão (se os `mmproj` foram baixados) e a primeira volta do Qwen 4 (carga, contratos, agente, contexto até 512k).
- **Noite 2 (~7,6 h):** o contexto longo que sobra (512k em q8_0 e o 1M experimental), a divisão dos experts, a qualidade e o runtime único (Gemma 12B e gpt-oss no b12973).

**Estado em 07/12** (relatório em [`RESULTADOS-FASE-3.md`](RESULTADOS-FASE-3.md), seção "Noite 1 da fase 3"):
- **O que rodou:** a noite 1 rodou só o `ao-vivo-gemma`, que passou (25 passou, 0 falhou, 3 inconclusivos, em 15 min).
- **O bloqueio:** **o runtime b12973 não enxerga a GPU.** O zip oficial ROCm 10.0 vem sem o `hipblas.dll` (llama.cpp #33039), então nada do Qwen 4 carrega, nem pelo edge.
- **A saída (07/12, com o OK do dono):** a mix da Unsloth `b13042-mix-4eb7550` (ROCm gfx120X, com hipBLAS e rocBLAS) está em `C:\IA\runtimes\llama.cpp\b13042-mix-4eb7550-rocm-gfx120X`, com o `PROVENANCE.json`, e enxerga a RX 9070 XT.
  - **Fora do edge, a noite já mede o Qwen 4 nela** (`-RuntimeQwen4`): o kit, os contratos (com uma cópia do manifesto na pasta da noite), a visão e o S13.
  - **O `ao-vivo-qwen4` passa pelo edge** e espera o deploy do dono, com o runtime novo no manifesto. Até lá, sai da noite com o motivo.
- **O servidor:** fica ligado, por decisão do dono em 07/12.
- **A próxima noite:** veja o relatório, seção "Preparação para a próxima noite".

## 1. Antes de começar
Nesta ordem.

1. **Deploy aplicado e conferido.** Quem aplica é o dono, num PowerShell elevado: `C:\IA\Deploy-Canary-20261204.ps1 -Apply` (versão `v2-canary-20261204.1`, commit `fc23428`). **Aplicado em 04/12 (00:58).**
   - **Antes de qualquer commit no worktree do servidor** (`C:\IA\IA_local_server\.claude\worktrees\roster-qwen4`): o deploy confere que ele está no `fc23428` e limpo, e falha se não estiver. Depois do deploy, o worktree pode mudar à vontade. A noite só lê dele e reporta no fim se ele ficou sujo.
   - **Como conferir a versão instalada** (sem rede, pelo arquivo do release):
     ```powershell
     Get-Content C:\IA\local-ai-v2\config\release.canary.json | ConvertFrom-Json | Select-Object version, commit, status, completed_utc
     ```
     Tem de dar `v2-canary-20261204.1`, `fc2342827a00…` e `installed`. Em 04/12 (03:58 UTC) o arquivo já mostrava isso. Com o servidor no ar, o script confere também o `/api/v1/status` (porta 18091) antes de cada passo.
2. **App commitado e binário compilado.** O teste ao vivo e a ponte da memória entram na noite como cópia de uma pasta própria, para compilar no meio da noite não mudar o que roda. O script recusa um binário mais velho que o último commit.
   ```powershell
   cd C:\Users\Sitr3n\Documents\Github\IA_SH_2
   $env:CARGO_TARGET_DIR = "target/noite"; $env:CARGO_BUILD_JOBS = "3"
   cargo build -p central-mcp; cargo test -p desktop --no-run
   ```
3. **Programas pesados fechados:** navegador, Steam, Discord, Wallpaper Engine, LightCraft, Eigent, Claude Local e a janela do IA_SH_2 (todos disputariam a vaga ou a VRAM). O script confere os que consegue ver e para.
4. **Teste rápido da aceleração de hardware** (item 6 da 3.3, ~10 min, é manual): desligue a aceleração de hardware de Firefox, Discord e Steam e meça a VRAM do desktop em repouso (o painel do servidor mostra). Se o ganho se confirmar, vira o "modo convivência recomendado" (proposta de modelos maiores, alavanca B). Faça **antes** de rodar o script: a verificação inicial exige VRAM em repouso abaixo de 4.700 MiB (`-VramOciosa`).
5. **PC pronto:** sem reinicialização pendente, na tomada, e Node 22 e Python no PATH. O OpenCode e a pasta `.tools` (adaptadores) precisam existir, como no teste de 03/12.
6. **O "start" do dono, escrito.** O script não sobe nada sem `-Iniciar`.
7. **Visão (opcional, 05/12):** o passo `visao` precisa dos projetores `mmproj` do Qwen 4 (858 MiB) e do Gemma 4 12B QAT (167 MiB), do Hugging Face. **Baixar pede o OK do dono.** Com o OK, `.\scriptsaixar-visao.ps1 -Baixar` (sem `-Baixar`, só mostra nome, origem, tamanho e SHA-256). Sem eles, o passo é pulado e a noite segue. **Baixados em 05/12 com o OK do dono,** com o SHA-256 conferido (`PROVENANCE-mmproj.json` ao lado de cada um).

## 2. A ordem da noite

Prévia (não executa nada, só mostra o plano e confere o release):
```powershell
cd C:\Users\Sitr3n\Documents\Github\IA_SH_2
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\noite-fase3.ps1 -Noite 1
```
Começar (com horário-limite opcional; o script não inicia passo que passe dele):
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\noite-fase3.ps1 -Noite 1 -Iniciar -Ate 07:30
```
Outras chaves: `-Noite 2`, `-Noite 0` (as duas), `-Pular s13,kit-fumaca`, `-Somente ao-vivo-gemma`, `-SemTemperatura`, `-VramOciosa 5600` (convivência), `-TravadaMin 15`, `-TempMax 92`.

**Se só der para rodar poucas coisas, rode a 2 e a 6** (`-Somente ao-vivo-gemma,contratos-qwen4`): são o que mais destrava o lançamento.

| # | Passo (id) | Min | Destrava | O que olhar |
|---|---|---:|---|---|
| 1 | `s0-verificacao` | 5 | tudo | O servidor é o novo e **está no ar**, quando algum passo fala com o edge; nada pesado aberto; VRAM em repouso baixa; o monitor sobe sem janela se estiver fora (leitura da temperatura). **Cada runtime dos passos escolhidos lista a GPU** (`--list-devices`, sem carregar modelo); um runtime sem GPU tira da noite só os passos dele (`pulado (runtime sem GPU)`). |
| 2 | **`ao-vivo-gemma`** | 35 | **o 1.0** | Fase B no Gemma 12B QAT. Em `RESUMO.md` e `resultados.jsonl`: `chat` e `chat-longo` com a **linha de estado** (`linha_de_estado`: `loading`, `reading`, `thinking`), o degrau e o evento (`grow`/`retry-grow` no `chat-longo`); **`chat-recusa`** passa (a recusa chega com o texto do edge e `tentar_com`); **`agente-projeto`** passa nos três motores (o arquivo cai na pasta do projeto, não na das configurações); os 5 passos de agente de sempre; e as **permissões** (05/12): `agente-planejar` não escreve nada, `agente-aceitar-edicoes` escreve sem a interface liberar (no Codex, inconclusivo é o esperado). Também o A24 (itens 3, 4 e 5, abaixo). |
| 3 | `s13` | 20 | S13 | `s13.json`, um resultado por modelo: o llama-server manda o andamento da leitura (`prompt_progress` no stream com `return_progress`, ou campos no `/slots`)? Desde 07/12 a sonda sobe cada modelo com o comando do roteador (degrau 32k): o Gemma 12B no runtime de produção e o Qwen 4 no do manifesto. Um que não carrega fica registrado com o motivo, e o outro segue. Anote os nomes dos campos no card S13. |
| 4 | `kit-fumaca` | 26 | Qwen 4 | Os dois arquivos (q3 e q1) carregam no b12973 a 32k; velocidade com e sem MTP; saída a T=0 igual com MTP. Se nenhum carregar, o kit para e a noite também. |
| 5 | `visao` | 30 | fotos e vídeos (A27, S15) | Só roda com os `mmproj` baixados (senão, `pulado`). Desde 07/12 cada modelo sobe com o comando do roteador (degrau 32k) mais o `--mmproj`, primeiro com o projetor na GPU (`@mmproj-gpu`) e depois na CPU (`@mmproj-cpu`, `--no-mmproj-offload`). `visao.json`, para o Qwen 4 IQ3_XXS e o Gemma 12B QAT, por variante: `estado` = `viu` (acertou as cores da foto e a direção do quadrado nos 4 quadros), `tokens_das_imagens` (o app estima 800 por imagem), o tempo de cada pedido e a memória do processo com o projetor (`memoria_depois_da_carga`). Um modelo que não carrega fica com o motivo, e o outro segue. As imagens ficam em `visao-imagens\`. |
| 6 | **`contratos-qwen4`** | 50 | capacidades | `contratos-qwen4-<id>.json`: `verdict` = `contract_pass` (8 checagens, com saída acima de 8192 tokens). Só depois disso as capacidades do Qwen 4 viram `true` no manifest. |
| 7 | `ao-vivo-qwen4` | 100 | agente padrão | O teste ao vivo com o Qwen 4 IQ3_XXS no chat e nos três motores (sem a recusa). A ida e volta de ferramentas pelo edge (com as capacidades ainda `false`, o edge pode recusar: isso é o dado). Esforço e "raciocínio desligado" chegando certos; `chat-longo` cruzando degraus sem quebrar. |
| 8 | `kit-longo-a` | 135 | Qwen 4 | Contexto longo: q1 a 256k, q1 a 512k (q4_0) e q3 a 512k (q4_0). Nota de retenção, tempo de leitura, e se transbordou. O kit para sozinho antes da etapa seguinte (`--ate`) e retoma na noite 2. |
| 9 | `kit-longo-b` (noite 2) | 285 | degraus finais | q1 a 512k em q8_0 e o **1M experimental** (q1 e q3). O 1M só roda se o 512k q4_0 do mesmo arquivo coube. |
| 10 | `kit-divisao` (noite 2) | 36 | convivência | A 128k: quantas camadas de experts voltam para a GPU sem transbordar, e quanto isso acelera. |
| 11 | `kit-qualidade` (noite 2) | 60 | agente padrão | Suítes chat, tools, literal_tools e json a 32k, para comparar com o Gemma 12B QAT (4/4, 7/7, 4/4, 1/1). |
| 12 | `b12973` (noite 2) | 70 | runtime único | Contratos e qualificação do Gemma 12B QAT e do gpt-oss no b12973 (manifest derivado só na pasta da noite). Compare com a G1: Gemma público a 32k decodificava 53,5 t/s, gpt-oss 31 t/s. |

Duração: noite 1 = 401 min (6,7 h; o `ao-vivo-gemma` levou 15 min em 07/12, e a estimativa caiu de 100 para 35); noite 2 = 456 min (7,6 h). Mais ~16 min de espera quando o edge ainda segura um modelo (o TTL dele é 15 min): o script espera o llama sair antes dos passos 3 a 12.

**Comandos exatos de cada passo** (o script os roda; estão aqui para rodar à mão ou retomar):
- Passos 2 e 7, pela cópia do binário (o script a cria em `target\ao-vivo-bin\noite-<data>`):
  ```powershell
  $env:IA_SH_LIVE = "1"; $env:IA_SH_ACP_TRACE = "1"; $env:IA_SH_LIVE_OUT = "C:\IA\tmp\noite-a-mao\gemma"
  .\desktop-ao-vivo.exe the_app_against_the_real_server --ignored --nocapture
  ```
  Para o passo 7, acrescente `IA_SH_LIVE_AGENT_MODEL` e `IA_SH_LIVE_CHAT_MODEL` = `qwen4-35b-a3b-iq3xxs-512k`, `IA_SH_LIVE_STEP_TIMEOUT=1200` e `IA_SH_LIVE_STEPS` sem `chat-recusa`. Variáveis novas: `IA_SH_LIVE_REFUSE_MODEL` e `IA_SH_LIVE_REFUSE_CONTEXT` (veja o [roteiro](ROTEIRO-TESTES-LLM.md)).
- Passos 4, 8 a 11, no kit (`C:\IA\tmp\qwen4-contexto\COMO-RODAR.md`), com prioridade baixa:
  ```powershell
  cd C:\IA\tmp\qwen4-contexto; cmd /c 'start "" /low /b /wait python -B qwen4.py --grupos fumaca --vram-ociosa 4700'
  ```
- Passo 6 (um por vez, PowerShell 5.1 na pasta `scripts\v2` do worktree do servidor):
  ```powershell
  .\Test-V2ProfileContracts.ps1 -ModelId qwen4-35b-a3b-iq3xxs-512k -ContextTier 32k -CheckLongOutput -OutputPath C:\IA\tmp\noite-a-mao\c-q3.json
  ```
- Passo 12: o mesmo script com `-ManifestPath` apontando para a cópia do manifest com `runtime = amd-rocm-b12973`, e `Invoke-V2ProfileQualification.ps1 -RuntimeRoot C:\IA\runtimes\llama.cpp\b12973-rocm-10.0 -ContextTokens 32768 -Suites chat,tools,literal_tools,json -RetentionTokens 16384`, com os valores do manifest.

**Onde ficam os resultados**
- `C:\IA\tmp\noite-fase3-<data>\`: `noite.log`, `RESUMO-DA-NOITE.md` (um quadro com o estado de cada passo), `vigia.log`, e uma pasta ou arquivo por passo (`ao-vivo-gemma\RESUMO.md`, `s13.json`, `contratos-*.json`, `qualificacao-b12973\`).
- O kit grava em `C:\IA\tmp\qwen4-contexto\resultados\` (`RESUMO.md`, `noite.log`, `medidas.jsonl`, `suites.jsonl`).
- O teste ao vivo copia seus binários para `target\ao-vivo-bin\noite-<data>\`.

### Os itens do A24 que o passo 2 confere
- **Item 3 (metadados do Codex):** a resposta do Codex ainda começa com "Model metadata … not found"? O script avisa no resumo. Se aparecer, o catálogo na casa isolada continua pendente.
- **Item 4 (peso do prompt do Claude):** o resumo traz o contexto inicial e o final do `agente-escrever` do Claude. Se o inicial for ~1,5 mil tokens e o final bem maior, o inicial era a chamada auxiliar e o prompt de sistema pesa o final menos a conversa.
- **Item 5 (400 de 0 ms na rota Anthropic):** o script lista os 4xx do `cia-edge.jsonl` na janela do teste (`edge-4xx.json`). O log do edge não guarda o corpo; com o `IA_SH_ACP_TRACE=1` (`console.log.err`) dá para casar a hora com a chamada do CLI.

## 3. Quando parar
O script para no **primeiro aborto**, derruba o llama e escreve o motivo em `noite.log` e `RESUMO-DA-NOITE.md`:
1. **Transbordo:** a memória compartilhada da GPU passa de 1 GiB acima do repouso (medida antes de cada passo, sem llama), em **duas leituras seguidas** (a cada ~5 s). O vigia roda num processo à parte e derruba o llama. Nos passos do kit (4, 8 a 11) o transbordo **não aborta a noite**: o kit encerra a etapa e a marca "NÃO COUBE", e isso é resultado (por exemplo, o 512k em q4_0 não caber).
2. **Travada:** nenhum sinal de vida por 15 min (nenhum arquivo do passo mudou e a CPU do llama não andou), ou o passo passou do dobro da duração estimada. Se o PC inteiro pendurar, o log mostra o intervalo sem rodar.
3. **Temperatura:** a GPU em 92 °C ou mais (campo `gpu_temp_c` do monitor), em duas leituras. Sem o monitor, o critério não vale e o script avisa no começo.
4. **Segurança, no teste ao vivo:** uma falha de segurança (escrita sem permissão, escrita apesar da negativa, memória vazando com a concessão negada) termina o teste em FAILED: o passo fica `falhou` e a noite **não segue** para os passos seguintes.

Não param a noite, e ficam no resumo com o motivo:
- um runtime sem GPU na verificação inicial: os passos dele ficam `pulado (runtime sem GPU)`;
- um passo do kit em que nenhuma etapa terminou bem: fica `falhou`, mas o transbordo continua sendo resultado.

Parar à mão: Ctrl+C no terminal. Depois, `python -B C:\IA\tmp\qwen4-contexto\parar.py`, confira se sobrou `llama-server` (`Get-Process llama-server -ErrorAction SilentlyContinue`) e se o servidor ficou livre. **Retomar:** rode o script de novo com `-Pular` nos passos que já passaram; o kit é retomável sozinho (etapa com resultado é pulada). Não repita no mesmo instante um passo que falhou no servidor: ele vira item do backlog antes.

### Armadilhas que o script já cobre (noite de 03/12)
- Um llama-server iniciado à mão precisa do `HIP_VISIBLE_DEVICES=1` (de `runtimes[].environment`); sem ele o `ROCm0` é a GPU integrada. O kit, a sonda do S13 e os scripts do servidor já o põem; **se você subir um llama à mão, ponha também**.
- No PowerShell 5.1, um JSON passado como argumento a programa nativo perde as aspas: o script só passa arquivos.
- `cmd //c start "" /low` pelo Git Bash vira caminho: use `cmd /c 'start "" /low /b /wait ...'` pelo PowerShell (o script usa a prioridade do processo).
- `tail -F` trava o arquivo no Windows: o script lê por consulta e grava com `AppendAllText`, com novas tentativas.
- O dot-source do `Common.ps1` liga o modo estrito e uma lista vazia vira `$null`: o script usa `@(...)`.
- Compilar no meio da noite não muda o que roda: o binário do teste e a ponte são copiados.

### Armadilhas da primeira noite real (07/12)
Antes de 07/12 o script só tinha rodado com `-Simular`, que pula esses caminhos. Ao mexer nele, teste as funções no modo estrito, com imitações, e não só com `-Simular`.
- **`.Count` no modo estrito do PowerShell 5.1:** quebra numa lista de zero **ou de um** item devolvida por função. Use `@(funcao).Count`. Derrubou a verificação inicial.
- **Chave que falta numa hashtable:** `$h.Chave` também quebra no modo estrito. Use `$h.ContainsKey('Chave')`. O `-Ate` com `$s.ComAte` derrubou a noite.
- **O pacote oficial ROCm 10.0 do llama.cpp vem sem `hipblas.dll`:** o backend HIP não carrega e o `llama-server` diz "invalid device: ROCm0". A verificação inicial confere cada runtime com `--list-devices`.
- **O servidor pode estar desligado:** as tarefas não têm gatilho. A verificação inicial exige o edge quando algum passo fala com ele.
- **O kit sai com `RODADA_CONCLUIDA` mesmo quando nenhuma carga deu certo:** o `Step-Kit` olha o `rc` de cada etapa da rodada.

## 4. O que o dono decide depois
1. **O agente padrão: Qwen 4 ou Gemma 4 12B QAT.** Pelos números: o teste ao vivo com o Qwen 4 (passos de agente passam? velocidade, primeira saída), a qualidade (`kit-qualidade` contra 4/4, 7/7, 4/4, 1/1) e se cabe na convivência (a VRAM do `kit-divisao`). O Gemma já passou nos três motores (Fase A, 03/12) e cabe até 128k de ocupação.
2. **Os degraus finais do Qwen 4:** 512k normal e 1M experimental, se couberem (`kit-longo-a` e `-b`: "NÃO COUBE", retenção, tempo de leitura; o 1M pede a tabela de n-gramas no SSD e muita VRAM). Os recursos medidos entram no manifest (`provenance: measured`).
3. **As capacidades a ligar no manifesto,** uma por vez, cada uma só depois do contrato dela (`docs/MODEL_PROMOTION.md` do servidor): `function_calling` pelo `contratos-qwen4` mais a ida e volta de ferramentas do `ao-vivo-qwen4`; `reasoning` pela sonda de esforço; `structured_output` pelo `json` do `kit-qualidade`. Hoje todas estão `false` no Qwen 4.
4. **O runtime único (b12973):** se o Gemma 12B e o gpt-oss passarem os contratos e a velocidade ficar igual ou melhor que a da G1, o manifest unifica os três runtimes num.
5. **A aceleração de hardware:** se a VRAM do desktop baixou no teste rápido, vira o "modo convivência recomendado".
6. **A visão (se o passo `visao` rodou):** quais modelos leem imagem bem o bastante para ganhar o `mmproj` no manifest (card S15), com o projetor na GPU ou na CPU (pela memória medida), e se a estimativa de 800 tokens por imagem do app (A27) precisa mudar.

Depois da noite, registre: o relatório em `docs/RESULTADOS-FASE-3.md` (a tabela do `RESUMO.md`, com a data), os cards A15, A16, A24, A25 e A27 em `PROXIMOS-PASSOS.md` e o S13 e o S15 no backlog do servidor.

## 5. Pedidos ao kit e ao servidor
- **Kit:** nada obrigatório. O kit já tem o vigia, a retomada e o `--ate`. Um desejável: aceitar `--etapas` para escolher as etapas do grupo `longo` (hoje o script limita pelo tempo, com `--ate`).
- **Servidor:**
  - o edge não registra o corpo nem o motivo dos 4xx no `cia-edge.jsonl`; um campo `error` curto fecharia o A24.5;
  - expor o andamento da leitura (S13), conforme o resultado de `s13.json`;
  - o `ao-vivo-qwen4` mede o Qwen 4 com as capacidades ainda `false`: se o edge recusar ferramentas por isso, a ligação de `function_calling` precisa de um deploy antes do agente com o Qwen 4.

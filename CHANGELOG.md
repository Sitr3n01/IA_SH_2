# Changelog

Formato livre, do mais novo para o mais antigo. Datas em dia/mês de 2026.

## 1.0.0-rc.1 (04/12)

Primeira versão candidata: o IA_SH_2 como a frente do IA Local, pronto para instalar no PC do dono.
Ainda falta a conferência no app Tauri real (feita pelo dono).

### Novidades
- **Instalação e atualização:** `scripts/atualizar.ps1` compila, instala em `%LOCALAPPDATA%\Programs\IA_SH_2` e guarda a versão anterior para voltar (`-Voltar`). O instalador NSIS por usuário está preparado (`scripts/instalador.ps1`, `apps/desktop/tauri.installer.conf.json`) e espera o `tauri-cli` e o NSIS. Veja [`docs/INSTALACAO.md`](docs/INSTALACAO.md).
- **Guia de uso:** [`docs/GUIA.md`](docs/GUIA.md).
- **Diagnóstico** (Configurações → Modelos e agentes): nove itens (servidor, tarefas, monitor, chaves, Node, OpenCode, adaptadores, ponte e pasta de trabalho), cada um com o conserto. Uma linha leva até ele na abertura, se faltar algo.
- **Início com o Windows:** o app abre na bandeja, sem janela, e, se o dono quiser, sobe o servidor junto (sem carregar modelo). A bandeja antiga do servidor (`cia-tray`) deixa de abrir sozinha.
- **O app sobe o monitor** do servidor, sem janela, num job que fecha com ele.
- **Linha de estado na resposta:** carregando o modelo (com a porcentagem), lendo o contexto, pensando e na fila, no lugar dos três pontos.
- **"Não cabe agora":** a recusa do edge chega com o texto, os números e o que fechar, no chat e na bandeja. "Tentar com 512k" repete a rodada num degrau que cabe.
- **Pasta de trabalho por projeto:** o agente das conversas do projeto trabalha na pasta dele; sem pasta, vale a das configurações.
- **Projetos:** cada projeto abre as conversas dele na barra lateral; a conversa nasce no projeto ou é movida pelo menu dela. O projeto não entra no prompt.
- **Bandeja do Windows com a central do servidor:** carrega, troca e descarrega modelos, inicia e encerra o servidor, abre o Claude Desktop. Fechar a janela deixa o app na bandeja; só há uma instância.
- **Adaptadores com versão presa:** `ferramentas/package.json` e o lock (`claude-agent-acp` 0.113.0 e `codex-acp` 2.12.1), instalados por `scripts/instalar-ferramentas.ps1` (`npm ci`).
- **Roster novo:** Gemma 4 12B QAT, Qwen 4 35B-A3B e gpt-oss 20B; saem os Qwen 3.x, o Inkling e o Gemma 26B (`modelos.toml`, textos e demonstração).
- **Permissões do agente** (à direita da pasta): Perguntar (o padrão), Aceitar edições, Planejar e Controle total, traduzidas para o modo de cada motor. O pedido de permissão fica preso ao compositor, acima da caixa de texto.
- **Barra lateral:** as conversas não têm mais o ícone de raio; a que está respondendo mostra três pontos animados à direita do nome.
- **Menos texto:** saem as descrições repetidas (modelos no menu, rodapés, cabeçalho do agente, linhas de Conta).
- **Catálogo de modelos do Codex** na casa isolada: some o aviso "Model metadata … not found".
- **Instalador NSIS por usuário:** `scripts/instalador.ps1 -BaixarNsis` gera `IA_SH_2_1.0.0-rc.1_x64-setup.exe` (cerca de 6,6 MiB).
- **Fotos e vídeos no chat (05/12):** o + do compositor anexa fotos e vídeos, e colar uma imagem também anexa. A foto é reduzida, e o vídeo vira até 8 quadros. Os anexos vão só para um modelo que o servidor diz que lê imagens, ficam guardados na conversa e aparecem como miniaturas no balão. Os projetos na barra lateral não têm mais o +.

### Correções
- O erro do Codex deixa de aparecer como resposta: vira erro e não é gravado.
- A chave do Claude passa como Bearer, o Codex roda sem busca na web e as sessões de agente paradas há 15 min são fechadas (rodada real de 03/12).

### Mudanças de versão
- `tauri.conf.json`: 0.1.0 → 1.0.0-rc.1. A versão do crate (`version.workspace` no `Cargo.toml` da raiz) segue em 0.1.0 até a 1.0.0.

## Antes (28/11 a 03/12)

- **28/11:** interface Ahri (design definitivo), memória pessoal com concessão a cada leitura, conversas guardadas e design dentro do app.
- **29/11:** painel do servidor com velocidade e anel de contexto; perfis por modelo (contexto adaptável); barra de título do Windows no tema; Memória e Projetos nas configurações; o app na bandeja do Windows.
- **30/11:** roteiro dos testes com modelos reais e teste ao vivo (`#[ignore]`, só com `IA_SH_LIVE=1`, rodado pelo dono).
- **03/12:** primeira rodada real contra o servidor instalado; conversas ligadas aos projetos; fechar a janela deixa o app na bandeja.

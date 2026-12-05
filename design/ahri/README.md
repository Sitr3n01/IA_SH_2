# Prévia da interface Ahri

Prévia visual isolada do IA_SH_2, preparada em 28/11/2026. A abertura usa fundo neutro, sem imagens ou partículas, com o compositor flutuante no centro da tela (desde 29/11/2026; antes ficava junto à base). O botão lateral é “Novo”, sem contorno. Não há seletor de personagem, cartões de sugestões nem painel de boas-vindas.

Os temas claro e escuro usam destaques em branco, preto e cinzas, sem rosa ou violeta na paleta da interface. Imagens mantêm suas cores naturais. Seleções, ações e menus abertos têm contraste definido; o vidro continua presente, com reflexos discretos.

Na área de conversa não há avatares nem cabeçalho de perfil/modelo. Apenas as mensagens do usuário têm balão, alinhado à direita. As respostas do assistente aparecem diretamente no fundo, com ação de copiar abaixo. Esta revisão foi aprovada pelo dono para versionamento em 28/11/2026.

A área de conversa está versionada em `1b30a6b`. Os ajustes seguintes retiram as cápsulas de modo, motor e modelo, inclusive com menu aberto e no hover, e deixam apenas o nome do chat no cabeçalho. O dono aprovou esse ponto de design para versionamento local em 28/11/2026.

Variação atual: barra de aproximadamente 54px, com + antes do texto e envio à direita; modo, motor e modelo abaixo, com seletores e menus de mesmo estilo. O motor ficava imediatamente antes do modelo; desde 29/11/2026 ele é o submenu "Motor" do menu de modelos (veja o refino abaixo). Ambiente local saiu do cabeçalho. Avisos reunidos em uma linha no rodapé e conjunto mais próximo da base. O painel de recursos mantém a largura da caixa. Os refinamentos posteriores à base `1edabe0` foram aprovados pelo dono para versionamento em 28/11/2026.

Perfil, configurações e tema estão juntos no rodapé compacto da sidebar, com ícones menores. O tema não fica mais no cabeçalho.

O usuário abre um menu contextual com perfil, configurações, aparência, memória e Sobre. A sidebar segue de Novo diretamente para Projetos, Fixados e Recentes, sem os três atalhos anteriores. Conversas e fixação são exemplos da prévia.

A sidebar tem itens uniformes de 40px com texto de 14px e destaque sem degradê ou faixa lateral. Não tem animações nem transições. No topo aparece somente o apelido do perfil, sem logo ou frase.

- Branch: `codex/ahri-ui-preview-20261128`.
- Worktree: `C:\Users\Sitr3n\Documents\Github\IA_SH_2-ahri-ui`.
- Interface: [abrir prévia](http://127.0.0.1:4328/apps/desktop/ui/painel.html).
- Análise e limites: [PORTABILIDADE.md](PORTABILIDADE.md).

Para servir novamente, a partir da raiz desta worktree:

```powershell
python -I -m http.server 4328 --bind 127.0.0.1 --directory .
```

Abra `http://127.0.0.1:4328/apps/desktop/ui/painel.html`. O HTML também pode ser aberto diretamente; armazenamento local e recursos do navegador podem variar nesse caso.

A interface usa dados de demonstração fora do Tauri. Enviar uma mensagem não chama o servidor de IA. O botão de lua/sol alterna o tema. Em Usuário → Todas as configurações fica a redução de movimento.

## Refino: perfis por modelo (29/11/2026)

Sem mudar a identidade visual, o menu do modelo ganhou dois submenus no mesmo padrão do antigo "Esforço", e as configurações ganharam duas seções.
- **Contexto:** "Automático (até X)" mais os degraus do modelo. O degrau experimental (1M) leva uma etiqueta discreta e, em hover ou foco, a linha "Lento; pode perder detalhes.". Degraus que só cabem no modo dedicado ficam desativados. Perfil fixo mostra uma linha só, desativada.
- **Esforço:** só os níveis liberados para o modo (os experimentais aparecem com a etiqueta quando "Liberar esforço experimental" está ligado), o padrão marcado e, quando o modelo permite, "Raciocínio: ligado/desligado". Sem raciocínio qualificado, o submenu mostra "Raciocínio indisponível neste modelo".
- **Configurações, Modelos e agentes:** o interruptor de esforço experimental e "Ajustes por modelo" (modelo, Chat/Agente, contexto, raciocínio, esforço, amostragem e saída máxima; campo vazio = padrão, mostrado como placeholder; Salvar e Restaurar padrões).
- **Aviso:** "Ampliando o contexto para <degrau>…" aparece na pílula de status, ao lado da do servidor, e some quando a resposta começa ou termina. Sem animação.

![Menu de esforço com níveis experimentais](evidencias/perfis-menu-esforco.jpg)

![Ajustes por modelo nas configurações](evidencias/perfis-ajustes-modelo.jpg)

![Raciocínio indisponível, tema escuro](evidencias/perfis-raciocinio-indisponivel-escuro.jpg)

## Refino: painel do servidor, contexto e motor no menu de modelos (29/11/2026)

Pedido e aprovado pelo dono. A identidade visual não muda: o painel novo usa o mesmo vidro, a mesma paleta monocromática e a mesma ausência de animação da barra lateral.
- **Painel "Servidor" à direita:** abre e fecha pelo ícone no canto direito do cabeçalho (o espelho do ícone da barra lateral) e lembra o estado. Em telas largas é uma terceira coluna; abaixo de 1100 px vira gaveta por cima, com fundo que fecha. Segue a lógica do monitor do servidor (`feat/monitor-ux`):
  - **Estado:** Ocioso, Na fila, Carregando (com quanto já está na placa), Lendo o prompt, Gerando (tok/s e saída), Ocupado, Em manutenção ou Servidor desligado.
  - **Recursos:** barras de VRAM, RAM física, commit, GPU e CPU para um modelo por vez (a "lente": o que carrega, o escolhido no painel, o do compositor, o carregado, o público). Para um modelo que não está carregado, o hachurado mostra o que ele somaria ("Com o modelo: 14,9 de 15,9 GiB"). O veredicto usa as regras do monitor: "Cabe agora · margem 5,5 GiB de RAM", "Faltam 0,6 GiB de RAM física", "Não cabe na VRAM declarada".
  - **Sensores, Avisos e Modelos:** velocidade, contexto da conversa, temperatura, energia, memória compartilhada, disco e fila; os avisos do monitor; cada modelo com Carregado, Cabe ou Não cabe e o motivo. Clicar num modelo muda a lente.
  - Sem o monitor, o painel mostra só o que o edge publica e diz isso no rodapé.
- **Velocidade e anel de contexto:** depois do seletor de modelo, nos dois compositores. A velocidade aparece ao vivo e, no fim, a medida pelos tokens. O anel só mostra o contexto: sem fundo nem contorno, nem com o painel aberto, e não abre nada. No hover ou no foco, um balão de três linhas: "Janela de contexto:", "58% cheia" (ou "menos de 1% cheia") e "273k / 475k tokens usados".
- **Motor no menu de modelos:** o seletor de motor saiu da barra nos dois modos. Agora é o submenu "Motor" no topo do menu de modelos, no mesmo padrão de Contexto e Esforço; no modo chat ele avisa "Usado no modo agente".

![Painel do servidor com a lente num modelo que não cabe e o balão do anel](evidencias/painel-servidor-claro.jpg)

![Painel do servidor, tema escuro](evidencias/painel-servidor-escuro.jpg)

![Submenu Motor dentro do menu de modelos](evidencias/menu-modelo-motor.jpg)

As capturas são da prévia no navegador, com dados de demonstração.

## Refino: painel completo do servidor (29/11/2026)

Pedido pelo dono: a UX nova do monitor do servidor (`feat/monitor-ux`: Monitor, Modelos, Rodada e Conexão) redesenhada no padrão do app, aberta pelo menu do usuário.
- **Acesso:** "Painel do servidor", no menu do usuário, logo depois de Memória. O painel lateral ganhou, no rodapé, o atalho "Abrir o painel completo".
- **Forma:** a mesma da página de memória. Um vidro com o título e uma frase; abas no estilo `mem-tab` (Visão geral, Modelos, Requisições, Conexão); cartões em `--canvas-raised`; linhas como os itens da memória; estados vazios tracejados. Monocromático, sem animação.
- **Visão geral:**
  - o estado com as cinco fases do monitor em pílulas (a atual preenchida), o título grande e a frase;
  - os recursos da lente em quatro cartões (número grande, barra com a projeção hachurada, nota) e o veredicto;
  - sete sensores com o traço da última hora;
  - avisos, outras ferramentas com modelo (LM Studio, Ollama…), as seis últimas requisições e a linha do tempo.
- **Modelos:**
  - a lista com o veredicto de cada modelo e, ao lado, o modelo escolhido: contexto, degraus, saída, cache K/V, pesos, raciocínio, compactação, runtime, checkpoints, o que requer e o papel no app;
  - as **habilidades** declaradas no manifesto (Chat, Streaming, Ferramentas, JSON estruturado, Raciocínio, Responses), as não liberadas riscadas;
  - abaixo, "Esta máquina": os processos na GPU e quem ocupa a RAM; e os modelos de outras ferramentas.
- **Requisições:** totais do período, filtros (Todas, IA Local, Externas, Falhas), a tabela e todos os eventos. A exportação da Rodada fica no monitor.
- **Conexão:** os endereços OpenAI, Anthropic, de controle e do monitor, com botão de copiar; a implantação, os runtimes e as regras de segurança.
- A página só lê: carregar, trocar e descarregar modelos continuam no monitor, com a confirmação do Windows.

![Menu do usuário com o Painel do servidor](evidencias/menu-usuario-painel.jpg)

![Painel completo: visão geral](evidencias/painel-completo-visao-geral.jpg)

![Painel completo: modelos e habilidades](evidencias/painel-completo-modelos.jpg)

![Painel completo, tema escuro](evidencias/painel-completo-escuro.jpg)

## Refino: profundidade e movimento (29/11/2026)

Pedido pelo dono. A identidade não muda: o movimento é curto e calmo, e a barra lateral e o painel do servidor continuam estáticos.
- **Início centralizado:** sem conversa aberta, o compositor fica no centro da tela, um pouco acima do meio (o centro óptico).
  - Ao mandar a primeira mensagem, ele desliza até a base enquanto a conversa aparece, numa transição de visualização de 420 ms. Na volta para "Novo", o caminho é o inverso.
  - A entrada com subida do compositor ficou só para a primeira abertura do app.
- **Profundidade em três níveis** (`--elev-1`, `--elev-2`, `--elev-3` em `ahri.css`, mais fundos no tema escuro):
  - cartões (ferramentas, pedidos, itens da memória, cartões do painel completo e das configurações) no nível 1;
  - flutuantes (compositor, menus, avisos, balão do anel e formulários da memória) no nível 2;
  - o diálogo de configurações no nível 3.
  - O foco no compositor ganhou um halo neutro de 4 px. O aviso deixou a borda escura e ganhou a borda do vidro.
- **Movimento:**
  - os menus sobem 4 px e aparecem em 140 ms (ao fechar, só somem);
  - o diálogo de configurações entra com um esmaecimento e o fundo também;
  - os avisos sobem 8 px;
  - o anel de contexto enche suavemente;
  - as abas do painel completo esmaecem ao trocar;
  - nas outras trocas de tela, o conteúdo esmaece e a barra lateral troca na hora;
  - a troca de tema esmaece a tela inteira em 280 ms.
- **Resposta aguardando:** até chegar o primeiro texto, raciocínio ou ferramenta, três pontos pulsam no lugar da resposta.
- **Redução de movimento:** o interruptor do app ou a preferência do sistema desligam tudo isso. Os três pontos ficam parados, e as transições de visualização nem começam.

![Início com o compositor no centro](evidencias/inicio-centralizado-claro.jpg)

![Início no tema escuro, com o halo de foco](evidencias/inicio-centralizado-escuro.jpg)

![Resposta aguardando: três pontos](evidencias/resposta-aguardando.jpg)

## Refino: barra do Windows, barras animadas, Memória e Projetos (29/11/2026)

Pedido pelo dono, depois de ver o app com o backend real.
- **Barra de título do Windows:** continua nativa (arrastar, encaixe do Windows 11, botões e teclado do sistema), mas nas cores do app, pelo DWM:
  - fundo igual à área da conversa (`#f5f5f5` no claro, `#161616` no escuro);
  - texto na tinta do tema e borda neutra;
  - glifos dos botões no modo do tema.
  - A interface avisa o app a cada troca de tema (comando `window_theme`). No Windows 10, a barra fica como o sistema desenha.
  - Sem o nome do app na barra (ajuste do dono, 29/11): ficam o ícone e os botões. O título da janela continua "IA_SH_2" na barra de tarefas e no Alt+Tab.
- **Barras laterais animadas:** a esquerda e o painel do servidor abrem e fecham deslizando em 300 ms (a coluna da grade anima, e o conteúdo é recortado, sem se espremer). Nas telas estreitas, as duas viram gavetas que deslizam, com um fundo que esmaece. Os itens da barra ganharam a transição do hover. A redução de movimento corta tudo.
- **Menu do usuário:** só Perfil, Painel do servidor e Todas as configurações. O tema fica no botão da lua da barra lateral.
- **Memória só nas configurações** (ajuste do dono no mesmo dia): sem item na barra lateral e sem página própria, como no ChatGPT e no Claude. O rótulo "Projetos" da barra lateral abre a página de projetos.
  - **Configurações → Memória:** o acesso dos agentes, as memórias salvas e o histórico de acesso.
  - **Acesso dos agentes:** o que a próxima conversa pode ler. Num pedido de um agente, as configurações abrem em Memória, e o cartão ganha a borda escura em volta e o halo de foco (sem faixa lateral), com "Permitir leitura" e "Negar". Fechar as configurações sem responder conta como negar.
  - **Configurações → Personalização → Sobre você,** como as instruções personalizadas: "Como os modelos devem te chamar?", "O que você faz?", "Como você prefere as respostas?", mais "Outros fatos" (assunto e fato). Tudo vira fatos do perfil (`nome`, `trabalho`, `preferencias`…).
  - **Memórias salvas,** como no Gemini e no ChatGPT: busca, "Nova memória" num campo rápido (a primeira linha vira o título; projeto e etiquetas opcionais) e cartões com as ações no hover e no foco, além de apagar com confirmação no próprio cartão.
  - **Histórico de acesso:** recolhido, só de leitura.
- **Projetos (novos):**
  - a página "Projetos", com busca, "Novo projeto" e cartões (nome, descrição, quantas memórias, quando mudou);
  - a página de cada projeto, como no Claude: as memórias do projeto à esquerda (com o mesmo campo rápido) e, à direita, "Sobre o projeto" (nome e descrição, que é o que um agente lê) e "Apagar projeto", em que as memórias ficam sem projeto.
- **Configurações → Personalização:** o campo de demonstração deu lugar a "Sobre você".

![Configurações → Memória: acesso dos agentes e memórias salvas](evidencias/configuracoes-memoria.jpg)

![Configurações → Personalização: Sobre você](evidencias/configuracoes-personalizacao.jpg)

![Projetos em cartões](evidencias/projetos-lista.jpg)

![Página de um projeto](evidencias/projeto-pagina.jpg)

## Revisão de ponta a ponta (29/11/2026)

Pedida pelo dono para achar inconsistências. Percorri na prévia todas as telas, os dois temas e as larguras de 1280, 1000, 700 e 375 px, com a CSP do app injetada. Os bugs estão no card A21 do backlog. Refinos:
- **Topo alinhado:** o cabeçalho tem 64 px, e o título fica na mesma linha (centro a 32 px) que o nome na barra lateral e "Servidor". Os botões do cabeçalho têm o tamanho dos das barras (32 px, raio 8), e o de abrir o painel não pula quando ele abre.
- **Bordas alinhadas:** mensagens, cartões do agente e compositor têm as mesmas bordas.
  - A rolagem reserva a calha da barra dos dois lados, e o compositor recua o mesmo tanto (medido em `painel.js`). A conversa não pula 5 px quando a barra aparece.
  - O modo agente usa a largura de leitura (800 px), como o chat. Antes, os cartões tinham 900 px.
  - O ícone de copiar alinha com a borda do texto da resposta.
- **Menu de modelos acima da caixa de texto:** abrindo para cima, ele fica acima do compositor, sem cobri-lo com o botão de enviar aparecendo ao lado. Sem espaço acima, fica junto do seletor.
- **Sem faixas laterais** (como no acesso à memória):
  - o pedido de permissão, enquanto espera, ganha borda escura em volta e o halo;
  - os avisos do painel do servidor viram uma lista com ponto.
- **Painel do servidor completo sem moldura,** como Projetos: os cartões ficam direto no fundo, sem cartão dentro de cartão. O título e a frase seguem os de Projetos.
- **Detalhes:**
  - numa conversa, o seletor de modo (travado) perde a seta;
  - o submenu Motor mostra só os nomes, e a nota aparece só no motor indisponível;
  - um sensor sem leitura mostra só "–", sem a unidade.

![Conversa: título, mensagens e compositor alinhados, com o menu acima da caixa de texto](evidencias/revisao-conversa-menu-alinhados.jpg)

![Agente: pedido de permissão na largura de leitura, sem faixa lateral](evidencias/revisao-agente-permissao.jpg)

![Painel do servidor completo, sem moldura](evidencias/revisao-pagina-servidor-aberta.jpg)

![Celular: a conversa ocupa a largura toda](evidencias/revisao-celular-conversa.jpg)

## Fora do roadmap: placeholders removidos (29/11/2026)

Decisão do dono, depois de comparar cada aba e menu com o roadmap (`docs/ARQUITETURA.md`, R1–R8, e o backlog). Tudo isto veio do protótipo Pergaminho na Fase 2 e não estava em nenhum requisito nem card:
- **Configurações:** saíram Notificações, Conectores e Plugins e Skills (só "Em breve"), Uso e desempenho (repetia o painel do servidor e o compositor) e Sobre (o dono pediu em seguida). Ficaram Conta, Preferências, Personalização e Memória (grupo Conta) e Modelos e agentes (grupo Ambiente).
- **Ícone de Modelos e agentes:** um chip no lugar da engrenagem, que era um polígono torto. Mesmo traço dos vizinhos. Os sete ícones que ficaram sem uso saíram do sprite.
- **Conta:** só o apelido, o nome deste espaço na barra lateral e no menu do usuário. Saíram a foto (não era gravada, e o design é sem avatares) e o nome completo (gravado, mas nada o usava; o backend mantém o valor que já existir). O que os modelos sabem de você continua em Personalização → Sobre você.
- **Compositor sem o +:** o menu tinha seis itens "Em breve" (arquivos da nuvem, plugin, projeto, pesquisa aprofundada, conselho de modelos, skills) e o anexo, que só aparecia na tela e não ia para o modelo. O texto começa alinhado com o seletor de modo embaixo. O anexo volta quando houver backend para ele. (Voltou em 05/12, só com fotos e vídeos; veja o refino daquele dia.)

![Compositor sem o +](evidencias/compositor-sem-mais.jpg)

![Configurações enxutas: Conta só com o apelido](evidencias/configuracoes-enxutas.jpg)

![Cinco abas, com o chip em Modelos e agentes](evidencias/configuracoes-modelos-chip.jpg)

## Bandeja do Windows (29/11/2026)

Pedido do dono: a bandeja do servidor (`cia-tray`) redesenhada no jeito do app, mais completa e dinâmica, e dentro do IA_SH_2. A barra lateral "Servidor" da janela principal continua como estava, só de leitura.
- **Onde fica:** um ícone do IA_SH_2 na área de notificação. O clique esquerdo abre uma janela de 360 × 600 junto do ícone, acima da barra de tarefas (ou abaixo, com a barra em cima), dentro da área útil do monitor. Ela fecha ao perder o foco e com Esc, como os painéis do Windows. O clique direito abre um menu: Abrir o IA_SH_2, Painel do servidor e Sair.
- **O que mostra**, nos tons da Ahri (sem as cores da bandeja do servidor):
  - **Cabeçalho:** a marca, o ambiente (CANARY) e a pílula do estado. O ponto é cheio quando há trabalho ou modelo pronto, e o fundo fica cheio no que pede atenção (desligado, sem espaço, degradado).
  - **Estado:** as frases da bandeja do servidor (pronto, em uso, na fila, "O modelo não cabe agora" com o motivo, degradado, desligado, iniciando). Durante uma ação, o que está sendo feito, o modelo e os segundos, com a barra de progresso (medida pelo monitor, ou correndo).
  - **Modelos:** um rádio, como na bandeja do servidor, com o veredicto do monitor ("Cabe na troca · margem 7,6 GiB de RAM", "Não cabe · faltam 0,8 GiB"). Embaixo, Carregar, Trocar para este e Descarregar, cada um com o motivo quando não pode (fila ocupada, não cabe, ação em andamento).
  - **Máquina:** VRAM, RAM e commit, com o que o modelo escolhido somaria (as barras deslizam até o valor novo), e GPU, temperatura, energia e velocidade.
  - **Claude Desktop:** Claude oficial e Claude Local, pela própria bandeja do servidor.
  - **Rodapé fixo:** Abrir o app, Painel (abre a página completa na janela principal) e Encerrar, com confirmação que diz quantos pedidos para. Desligado, o estado oferece "Iniciar o servidor".
- **Uma ação por vez**, e as que tiram o modelo de alguém esperam a fila esvaziar e a resposta do app terminar (o backend confere de novo). O aviso no fim diz quanto levou ("Gemma 12B QAT carregado em 3 s").
- O tema é o da janela principal e acompanha a troca feita lá.

![Bandeja: trocando de modelo, com o tempo e a barra de progresso](evidencias/bandeja-trocando.jpg)

![Bandeja: máquina, sensores e Claude Desktop](evidencias/bandeja-maquina-claude.jpg)

![Bandeja no tema escuro](evidencias/bandeja-escuro.jpg)

## Refino: conversas nos projetos e fechar para a bandeja (03/12/2026)

Decisões do dono em 03/12.
- **Conversas nos projetos:** a página do projeto ganhou a seção "Conversas", acima das memórias, com as conversas dele em linhas no jeito da barra lateral (o ícone de agente só nas de agente, e o "hoje", "ontem" ou a data à direita).
  - **Nova conversa** no projeto abre o início com o título "Nova conversa em <projeto>", e a conversa nasce nele. "Novo" (e Ctrl+K) continua sendo uma conversa sem projeto.
  - **Mover para projeto**, no menu da conversa na barra lateral, troca a linha por uma escolha de projeto (ou "Sem projeto"), com Cancelar e Mover, como o renomear e o apagar. Sem projetos, o item some.
  - **Apagar o projeto** deixa as conversas dele sem projeto, como as memórias. "Recentes" continua com todas as conversas.
  - **O projeto não entra no prompt:** um agente só lê a memória (inclusive a descrição do projeto) com a concessão do dono.
- **Fechar a janela** pelo X ou Alt+F4 só a esconde: o app fica na bandeja, com as conversas e as sessões de agente. "Sair", no clique direito do ícone, encerra. Abrir o app de novo traz a janela de volta, em vez de criar uma segunda instância.

![Página do projeto com as conversas dele](evidencias/projetos-conversas.jpg)

![Mover uma conversa para um projeto, na própria linha](evidencias/conversa-mover-projeto.png)

## Refino: linha de estado na resposta e pasta de trabalho do projeto (04/12/2026)

Decisões do dono em 04/12.
- **Linha de estado na resposta:** no lugar dos três pontos, uma linha discreta diz o que o servidor faz com o pedido enquanto a resposta não mostra nada novo:
  - "Carregando o modelo · 40%", quando o monitor mede a carga;
  - "Lendo o contexto · 1 min 20 s";
  - "Pensando · 312 tokens", quando o modelo gera sem texto visível, como o Claude, cujo raciocínio não chega ao app;
  - "Na fila: o servidor atende o Claude Local", quando outro programa ocupa a vaga.

  Um ponto pulsa antes do texto (parado com a redução de movimento). Depois de 30 s aparece "Esc interrompe". A linha some quando a resposta começa a aparecer e volta se ela ficar parada de novo, por exemplo no agente, entre uma chamada e outra. Ela lê o mesmo retrato do painel do servidor, uma vez por segundo, só enquanto a rodada dura.
  - **Limite:** o servidor ainda não diz quantos tokens do prompt já leu, por isso a leitura mostra o tempo, e não "120 mil de 470 mil".
- **Pasta de trabalho do projeto:** a página do projeto ganhou o cartão "Pasta de trabalho", na coluna lateral, entre "Sobre o projeto" e "Apagar projeto".
  - "Escolher…" abre o seletor de pastas do Windows.
  - "Usar a padrão" volta à pasta das configurações. O rótulo é curto para os dois botões caberem numa linha.
  - O agente das conversas do projeto trabalha nessa pasta: as que nascem nele e as que são movidas para ele.
  - A pasta fica no `conversas.db`, e não na memória que os agentes leem. Apagar o projeto a esquece.
- Conferido na prévia com a CSP do app injetada: nenhuma violação.

![Linha de estado: carregando o modelo](evidencias/conversa-linha-de-estado.jpg)

![Pasta de trabalho na página do projeto](evidencias/projeto-pasta-de-trabalho.jpg)

## Refino: projetos nas configurações, botão da pasta, diagnóstico e "Não cabe agora" (04/12/2026)

Decisões do dono em 04/12, aprovadas numa prévia antes de entrar no app. Elas substituem a página de projeto do refino de 03/12 e o cartão de pasta do refino anterior.
- **Projetos na barra lateral:** cada projeto abre e fecha a lista das conversas dele (o app lembra quais estavam abertas) e mostra um + ao passar o mouse, que começa uma conversa nele. A conversa aberta deixa o projeto dela aberto. "Recentes" fica com as conversas sem projeto, para nenhuma aparecer duas vezes.
- **A página do projeto foi para as configurações** (Ambiente → Projetos):
  - a lista tem busca e "Novo projeto";
  - a página de um projeto tem Sobre o projeto, Pasta de trabalho, Conversas (com "Nova conversa"), Memórias do projeto e Apagar projeto;
  - o rótulo "Projetos" da barra lateral e o chip de projeto de uma memória abrem essa página;
  - a página de projetos da área principal saiu.
- **Um projeto é uma pasta do computador:** "Novo projeto" abre o seletor de pastas do Windows ("Pasta do novo projeto"), o projeto leva o nome da pasta e a página dele abre com o cursor na descrição. Uma pasta que já é de um projeto abre esse projeto.
- **Botão da pasta no compositor, só no modo agente:** à direita do seletor de modo, mostra o projeto, ou a pasta padrão, onde o agente trabalha. O menu dele, no jeito dos outros harnesses, tem:
  - a busca "Pesquisar projetos";
  - os projetos, cada um com o caminho embaixo;
  - "Sem projeto", que usa a pasta padrão;
  - "Novo projeto" e "Gerenciar projetos".

  No início, escolher um projeto marca a próxima conversa ("Nova conversa em IA_SH_2"). Numa conversa, move a conversa, e o agente reabre na pasta nova na mensagem seguinte.
- **Diagnóstico** (Modelos e agentes, no topo): nove itens com "Pronto" ou "Falta", e o conserto quando há um:
  - os itens são o servidor, as tarefas do Windows, o monitor, as chaves, o Node, o OpenCode, os adaptadores, a ponte de memória e a pasta padrão;
  - os consertos são "Copiar comando" (o script dos adaptadores, o `npm` do OpenCode) e "Escolher…" (a pasta padrão);
  - o resumo diz se falta algo para o app inteiro ou só para o modo agente;
  - na abertura, se algo faltar, uma linha discreta embaixo do compositor do início leva até ele.
- **Ao ligar o computador** (Preferências):
  - "Abrir o IA_SH_2 com o Windows" põe o app na chave `Run` do usuário, que abre direto na bandeja (`--bandeja`), e desabilita a bandeja antiga do servidor como o Gerenciador de Tarefas faria. Desligar desfaz só o que o app gravou.
  - "Iniciar o servidor junto", ligado por padrão, sobe o servidor ao abrir o app, sem carregar modelo.
- **"Não cabe agora."** na própria resposta, quando o servidor recusa por falta de memória:
  - o texto do edge, como veio;
  - "Tentar com 512k", o maior degrau que cabe agora, segundo o status do edge. Ele repete a mensagem só nesta rodada, sem gravá-la de novo;
  - "Abrir o painel do servidor".
- Conferido na prévia com a CSP do app injetada, nos temas claro e escuro: nenhuma violação nem erro no console.

![Menu da pasta no modo agente](evidencias/compositor-menu-da-pasta.jpg)

![Projetos na barra lateral, com as conversas](evidencias/barra-lateral-projetos.jpg)

![Conversa do agente no projeto, tema escuro](evidencias/compositor-pasta-tema-escuro.jpg)

![Projetos nas configurações](evidencias/configuracoes-projetos.jpg)

![Projeto novo a partir da pasta](evidencias/projeto-novo-da-pasta.jpg)

![Diagnóstico em Modelos e agentes](evidencias/diagnostico.jpg)

![Ao ligar o computador, em Preferências](evidencias/preferencias-ao-ligar-o-computador.jpg)

!["Não cabe agora" na resposta](evidencias/nao-cabe-agora.jpg)

## Refino: o Qwen 4 nos menus e no anel (04/12/2026)

- **Contexto:** o automático diz até onde sobe ("Automático (até 512k)"), e o 1M aparece como experimental. Os rótulos de mil k viram "M" no menu, no anel, na bandeja e no botão da recusa ("Tentar com 1M").
- **Anel de contexto:** segue o degrau escolhido. Com o 1M escolhido, a janela é de 1M, e não mais o teto automático. Uma escolha nova descarta a janela medida na rodada anterior.
- **Esforço com o raciocínio desligado:** o menu mostra "Desligado", sem nível marcado. Escolher um nível liga o raciocínio de novo.
- Conferido na prévia, sem erro no console.

![Degraus do Qwen 4 no menu de contexto](evidencias/qwen4-degraus-de-contexto.jpg)

## Refino: menos texto (04/12/2026)

Pedido do dono: tirar os textos que só repetem o que a tela já mostra.
- **Saíram:**
  - a linha de baixo de cada modelo no menu;
  - o rodapé fixo "Sua memória só entra na conversa quando você permite." (na prévia do navegador, o rodapé fica só com o selo de demonstração);
  - o cabeçalho "Agente · motor · modelo" da conversa do agente e a nota "O agente pede sua permissão antes de agir.";
  - em Conta, a prévia do apelido, "Seu espaço" e "Privacidade" (fica só o apelido);
  - "Perfil local" no menu do usuário;
  - o rodapé das configurações;
  - a nota técnica de Modelos e agentes;
  - a frase de abertura de Memórias salvas;
  - a introdução do Painel do servidor.
- **Ficaram mais curtos:** Projetos, "Abrir o IA_SH_2 com o Windows", "Iniciar o servidor junto" e o esforço experimental.
- **Corrigidos:**
  - a pasta padrão não é mais "obrigatória no modo agente": vale para as conversas sem projeto ou de projeto sem pasta;
  - na página do servidor, carregar e trocar modelos fica na bandeja do app.
- Conferido na prévia, sem erro no console. O CSS das peças que saíram foi junto.

![Menu de modelos só com os nomes](evidencias/menu-de-modelos-enxuto.jpg)

![Conta só com o apelido](evidencias/conta-so-apelido.jpg)

![Conversa do agente sem cabeçalho nem nota](evidencias/conversa-do-agente-enxuta.jpg)

## Refino: sem o raio, com pontos na conversa que responde (04/12/2026)

- O ícone de raio das conversas do agente saiu da barra lateral e da página do projeto: todas as conversas aparecem do mesmo jeito.
- A conversa que está respondendo, chat ou agente, mostra os mesmos três pontos animados da resposta à direita do nome, no lugar do botão de ações. Passar o mouse (ou o foco do teclado) troca os pontos pelo botão. Com a redução de movimento, os pontos ficam parados.
- Conferido na prévia: os pontos aparecem com a rodada e somem quando ela termina, inclusive quando o agente espera uma permissão.

![A conversa que responde, com os três pontos](evidencias/barra-lateral-respondendo.png)

## Refino: a permissão presa ao compositor e as permissões do agente (04/12/2026)

Pedidos do dono no QA de 04/12.
- **O pedido de permissão saiu da conversa e foi para o compositor:**
  - ele aparece logo acima da caixa de texto, na mesma largura e com o mesmo contorno, e a caixa perde os cantos de cima enquanto ele está aberto;
  - traz o título, o motor e o projeto, o comando, a descrição e três botões numa linha: "Negar", "Permitir nesta sessão" (o alcance da regra vai no título do botão) e "Permitir uma vez";
  - responder fecha o painel e mostra um aviso curto;
  - o painel também fecha quando a rodada termina;
  - o estado "Aguardando você" e as "Opções de autorização" saíram.
- **Permissões do agente, à direita da pasta** (só no modo agente):
  - quatro modos: Perguntar (o padrão), Aceitar edições, Planejar e Controle total;
  - a escolha fica nas configurações e vale para as próximas mensagens;
  - no Controle total, o seletor fica em destaque e um aviso confirma a troca.

  Cada motor traduz o modo para o dele:

  | Modo | Claude | Codex | OpenCode |
  |---|---|---|---|
  | Perguntar | `default` (Manual) | `read-only` | edit e bash perguntam, webfetch negado |
  | Aceitar edições | `acceptEdits` | `workspace-write` | edit liberado, bash pergunta |
  | Planejar | `plan` | `read-only`, com as edições negadas pelo app | edit negado, bash pergunta |
  | Controle total | `bypassPermissions` | `agent-full-access` (sem sandbox, com internet) | tudo liberado |

  O "Auto review" do Codex e o "Auto" do Claude, em que o próprio motor aprova, não entram. As concessões de memória continuam pedidas em qualquer modo.

  Limites que os testes mostraram:
  - **Mudar o modo troca a sessão.** A próxima mensagem leva o histórico reinjetado.
  - **Planejar:** o app nega sozinho os pedidos de edição, de apagar e de mover, e avisa.
  - **Codex no Windows:** ele escreve por comandos do PowerShell, e não por edição. Por isso:
    - em "Aceitar edições" ele ainda pergunta, porque a sandbox do Windows não está ligada na casa isolada;
    - em "Planejar", esses comandos vão para o dono decidir.
  - **OpenCode:** ele não tem modo de sessão; tudo vem da config.
  - **Controle total não contém o agente:** nos três motores, o agente pode abrir o arquivo da memória direto, sem a concessão da ponte. O texto do modo diz isso.
- Conferido na prévia nos temas claro e escuro, sem erro no console.

![Permissões do agente](evidencias/permissoes-do-agente-menu.jpg)

![O pedido de permissão preso ao compositor](evidencias/permissao-no-compositor.jpg)

![O pedido no tema escuro](evidencias/permissao-no-compositor-escuro.jpg)

## Refino: o menu de permissões enxuto e sem o selo da prévia (05/12/2026)

- O menu de permissões ficou só com os quatro nomes, sob o título "Permissões". A descrição de cada modo aparece ao passar o mouse.
- Ao escolher o Controle total, o aviso diz que o agente pode ler a memória sem pedir.
- O selo "Prévia Ahri · conteúdo de demonstração" saiu da prévia do navegador. O compositor da conversa ganhou uma margem até a borda da janela, alinhada com o rodapé da barra lateral.

![Menu de permissões só com os nomes](evidencias/permissoes-enxuto.jpg)

## Refino: fotos e vídeos pelo + do compositor, sem + nos projetos (05/12/2026)

- **Decisão do dono:** o + sai da barra lateral e volta ao compositor, para anexar fotos e vídeos. Isso revê o "Compositor sem o +" de 29/11: agora o anexo tem backend e vai para o modelo.
- **O +:**
  - fica à esquerda do texto, do tamanho do botão de enviar e sem fundo;
  - só aparece no modo chat;
  - com um modelo que não lê imagens, fica apagado, e o aviso diz o motivo.
- **Os anexos antes do envio:** uma fileira de miniaturas acima do texto, dentro do mesmo vidro. O vídeo leva um selo de play, e o × aparece ao passar o mouse. Colar uma imagem na caixa de texto também anexa.
- **Na conversa:** as miniaturas ficam no balão, acima do texto. Só as imagens têm cor.
- **Na barra lateral:** o projeto fica só com o nome e a seta. A conversa nasce no projeto pelo botão da pasta, no modo agente, ou por "Nova conversa", na página dele.

![O + e os anexos no compositor](evidencias/anexos-compositor.jpg)

![Os anexos no balão da mensagem](evidencias/anexos-conversa.jpg)

![Os anexos no tema escuro](evidencias/anexos-conversa-escuro.jpg)

## Evidências

Versão atual:

- [Seletores sem cápsula](evidencias/seletores-sem-capsula-claro.jpg).

- [Conversa sem avatares: claro](evidencias/chat-resposta-livre-claro.jpg) e [escuro](evidencias/chat-resposta-livre-escuro.jpg).

- [Tema claro com imagens coloridas](evidencias/tema-neutro-imagens-coloridas-claro.jpg) e [escuro com menu aberto](evidencias/tema-neutro-imagens-coloridas-escuro.jpg).

- [Tema monocromático claro](evidencias/tema-monocromatico-claro.jpg) e [escuro](evidencias/tema-monocromatico-escuro.jpg).

- [Sidebar uniforme clara](evidencias/sidebar-uniforme.jpg) e [escura](evidencias/sidebar-uniforme-escura.jpg).

- [Menu do usuário](evidencias/menu-usuario.jpg).
- [Projetos, Fixados e Recentes](evidencias/sidebar-projetos-fixados.jpg).

![Rodapé compacto da sidebar](evidencias/sidebar-rodape.jpg)

![Rodapé no tema escuro](evidencias/sidebar-rodape-escuro.jpg)

Detalhe da barra de mensagem:

![Seletor de motor antes do modelo](evidencias/seletor-motor-detalhe.jpg)

Comparação anterior, com a barra compacta:

![Barra compacta e avisos em uma linha](evidencias/barra-compacta-detalhe.jpg)

Comparação anterior, com o novo seletor de modo:

![Seletor de modo com o mesmo estilo do modelo](evidencias/seletor-modo.jpg)

Versão aprovada em `1edabe0`:

![Painel de recursos alinhado à caixa mais fina](evidencias/recursos-alinhados.jpg)

Comparação anterior, com seletores abaixo:

![Seletores abaixo da caixa de mensagem](evidencias/barra-abaixo.jpg)

Comparação anterior, com seletores internos:

![Seletores dentro da caixa de mensagem](evidencias/barra-interna.jpg)

Versão anterior, salva em `51fb164`:

![Abertura com fundo neutro e botão Novo sem contorno](evidencias/inicio-neutro.jpg)

Capturas históricas da primeira adaptação, anteriores à remoção de fundos e partículas:

![Abertura clara](evidencias/inicio-claro-1280.jpg)

![Abertura escura](evidencias/inicio-escuro-1280.jpg)

![Conversa escura](evidencias/conversa-escuro-1280.jpg)

![Layout estreito](evidencias/mobile-390.jpg)

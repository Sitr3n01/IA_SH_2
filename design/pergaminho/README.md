Pergaminho é a cara do IA_SH_2, o app central que conversa com os modelos locais: papel quente, tinta escura, um único acento teal. A interface fica quieta para o conteúdo (a resposta, o comando, o diff) ocupar o primeiro plano. Densidade compacta, superfícies planas, cada cor com um papel.

## Princípios

- **Papel e tinta.** Todo fundo é `canvas`, e os cartões sobem um degrau para `canvas-raised`. Nunca use branco puro (`#ffffff`) como superfície.
- **Um acento só.** `accent` marca onde a pessoa está: o item ativo da barra lateral, o chip ligado, o modo em uso, o selo NOVO e o anel de foco. Não introduza outra cor de destaque; `danger` e `warning` são estados, não acento.
- **Calma tipográfica.** Só pesos 400 e 500. A hierarquia vem de tamanho, cor (`ink` contra `ink-muted`) e espaço, nunca de negrito.
- **Plano.** Uma sombra existe (`shadow-subtle`), e só em cartões. O resto se separa por cor de fundo e pelo traço fino `line`. Sem gradientes, desfoques ou imagens decorativas. A única exceção é o brilho `accent-glow` em volta do compositor focado.
- **Quem decide é a pessoa.** Toda ação de agente que muda arquivos, roda comandos ou lê a memória aparece como um pedido explícito (`PermissionRequest`, `MemoryRequest`), nunca como uma notificação que some sozinha.

## Voz

- Português do Brasil, frases curtas, verbo primeiro nos botões: "Permitir uma vez", "Negar", "Enviar".
- Nomes que a pessoa reconhece: Chat, Agente, Memória, Motor, Modelo. Não "slot", "lease", "ACP" nem "endpoint".
- Erros dizem o que aconteceu e o que fazer: "O agente está em uso. Seu pedido é o 2º da fila." Sem desculpas, sem exclamação, sem emoji.
- Números com a unidade e no formato brasileiro: "128k de contexto", "8,5 t/s", "11,7 GiB".

## Cor

- **Texto:** `ink` em `canvas`, `canvas-raised`, `sidebar` e nos fundos `*-soft`. `ink-muted` para rótulos e texto secundário. `ink-faint` só para texto desativado: fica abaixo de 4,5:1 e não pode carregar informação.
- **Bordas:** `line` é decorativa (fica abaixo de 3:1). Onde a borda é a única pista de que há um controle (checkbox, radio, o contorno do pedido de permissão), use `control-edge`.
- **Preenchimento de destaque:** `accent` com o texto em `on-accent`. O botão cheio é `ink` com o texto em `on-ink`, o único botão cheio do dia a dia.
- **Estados:** `danger` para o que não se desfaz e para falhas; `warning` para alertas que não bloqueiam (VRAM transbordando, contexto perto do limite, motor desativado). Sempre com palavra ou ícone ao lado: a cor nunca é a única pista. Não há verde de "sucesso": concluído é `ink` com um ícone de visto.
- **Não use o acento como cor de texto em conteúdo.** Links em respostas são `ink` sublinhados com `control-edge`.

## Tipografia

- Família `sans` (Hanken Grotesk) para tudo; `mono` (Geist Mono) para comandos, caminhos, diffs e nomes de modelo e de ferramenta.
- `display` só na saudação da tela vazia; `title` no topo de uma conversa ou tarefa; `body-lg` para respostas e para o compositor; `body` para a interface; `body-medium` no botão cheio e no título dos pedidos; `small` para rótulos de seção e metadados; `caption` para selos e o número da fila.
- Espaçamento entre letras zero, exceto `caption` (0,02em).

## Espaço e layout

- Grade de 4px: `space-1` 4, `space-2` 8, `space-3` 12, `space-4` 16, `space-8` 32.
- Duas colunas: barra lateral fixa de `sidebar-width` (260px) e a coluna principal centralizada até `content-max` (900px). Na tela vazia, o compositor fica centralizado até `composer-max` (720px), com a grade de sugestões em duas colunas embaixo. Numa conversa, ele desce para a base da coluna.
- `space-2` entre elementos irmãos, `space-4` dentro de cartões, `space-8` entre seções.

## Forma

- `radius-sm` (6px) no botão fantasma; `radius-md` (12px) no compositor, nos campos, no botão cheio e no item ativo da barra lateral; `radius-lg` (16px) em cartões; `radius-full` em chips, selos e no seletor de modo.

## Estados

- **Hover:** o texto passa de `ink-muted` a `ink`; nos itens de navegação e nos chips, o fundo vira `accent-soft`.
- **Foco:** anel sólido de 2px em `accent`, a 2px do controle, em todo elemento interativo. Fica a 6:1 sobre o `canvas` no claro e a 7:1 no escuro.
- **Desativado:** texto `ink-faint`, sem fundo, cursor bloqueado, e um motivo escrito ao lado quando não for óbvio ("Chat indisponível enquanto o agente trabalha").
- **Ativo ou selecionado:** fundo `accent`, texto `on-accent`.

## Chat e agente

- Os dois modos dividem uma GPU: enquanto um trabalha, o outro aparece desativado no `ModeSwitch`, com o motivo e a posição na fila.
- O que está ocupando o servidor aparece numa `StatusPill` no topo: Livre, Chat ativo, Agente ativo, Ocupado por outro app, VRAM no limite.
- Cada ação do agente vira um `ToolCall` na linha do tempo, com título, tipo e estado (em andamento, concluída, falhou). Diffs e comandos ficam em `mono`.
- Pedido de permissão: o que vai acontecer (o comando ou o diff, por inteiro), quem pede (motor e modelo), e no máximo três escolhas, nesta ordem: **Permitir uma vez** (cheio), **Sempre para este comando** (fantasma) e **Negar** (fantasma). Se a ação apaga, sobrescreve ou sai do workspace, uma faixa `danger-soft` diz isso em palavras. "Permitir" nunca é o padrão do Enter.
- Pedido de memória: qual parte da memória (perfil, projetos, memórias), para quem (motor, modelo) e para onde os dados vão. "Modelo local" ou "nuvem: <provedor>" vem sempre escrito. A nuvem ganha uma faixa `warning-soft`.

## Iconografia

- Traço de 1,6px, 16px, cantos e pontas arredondados, na cor do texto ao lado (`ink` ou `ink-muted`). Nunca colorido, exceto o ícone de uma faixa de risco ou de alerta, que acompanha `danger` ou `warning`.
- Conjunto recomendado para o app: Lucide (licença ISC). As prévias deste sistema usam desenhos simples no mesmo estilo; troque pelos ícones do Lucide de mesmo nome ao implementar.
- Sem logotipo: a marca é o nome "IA_SH_2" em `sans` 500, a 16px, no topo da barra lateral.

## Temas

- Claro é o tema principal e o primeiro da lista; escuro é o mesmo papel à noite (carvão quente, tinta clara).
- No escuro, o acento clareia e o texto sobre ele escurece (`on-accent`), e a sombra fica mais densa para continuar visível.
- Toda cor passa por token; nada de valor literal num componente.

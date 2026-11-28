# Composer

O campo onde a pessoa escreve: o maior elemento interativo da tela, com motor, modelo e memória em chips logo abaixo do texto.

- Fundo `canvas`, borda `line`, `radius-md`, padding `space-4`. Com foco, ganha o brilho `accent-glow` (4px), o único efeito decorativo do sistema.
- Texto em `body-lg`; placeholder em `ink-muted`.
- Barra inferior: chips do motor, do modelo e do escopo de memória, e o botão de enviar (36×36, fundo `ink`, ícone em `on-ink`, `radius-md`) à direita. Sem texto para enviar, o botão fica desativado (fundo `line`, ícone `ink-faint`).
- Na tela vazia, ele fica centralizado até `composer-max`; numa conversa, preso à base da coluna.
- O consumidor fornece o texto, os chips e o estado de envio. Enter envia e Shift+Enter quebra a linha. Quando o modo está bloqueado, o envio entra na fila e o botão diz isso no rótulo acessível ("Enviar para a fila").

# Button

O botão fantasma é o padrão; o botão cheio (`ink`) marca a ação principal da vista, uma por vez.

- **Fantasma** (padrão): fundo transparente, texto `ink-muted`, borda `line`, `radius-sm`, padding `space-2` × `space-3`, estilo `body`. É para ações secundárias e controles de navegação.
- **Cheio** (`pg-btn--filled`): fundo `ink`, texto `on-ink`, `radius-md`, estilo `body-medium`. Enviar, Permitir uma vez, Salvar. No máximo um por vista.
- **Perigo** (`pg-btn--danger`): fundo `danger`, texto `on-danger`. Só na confirmação de algo que não se desfaz, e o rótulo diz o quê ("Apagar 3 arquivos"), nunca só "OK".
- **Desativado**: texto `ink-faint`. Diga ao lado por que está desativado quando não for óbvio.
- O consumidor fornece o rótulo (verbo primeiro) e, opcionalmente, um ícone de 16px à esquerda.
- Não use o acento como fundo de botão: `accent` é estado (o que está ativo), não ação.

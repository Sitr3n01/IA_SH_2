# ModeSwitch

Seletor entre Chat e Agente que mostra quem está usando o servidor; enquanto um modo trabalha, o outro fica indisponível.

- Trilho com borda `line` e fundo `canvas-raised`, `radius-full`, padding `space-1`. Cada opção tem ícone e rótulo em `body`.
- Modo atual (`aria-checked="true"`): fundo `accent`, texto `on-accent`.
- Modo bloqueado (`aria-disabled="true"`): texto `ink-faint`, e logo abaixo uma linha `pg-mode__why` (estilo `small`, `ink-muted`) com o motivo e a posição na fila.
- O consumidor fornece o modo atual, se o outro está bloqueado, o motivo e a posição na fila. Um pedido feito no modo bloqueado entra na fila e não é descartado.
- Não esconda o modo bloqueado: a pessoa precisa ver que ele existe e por que está parado.

# Chip

Pílula que liga e desliga uma opção: o motor do agente, o modelo, o escopo de memória.

- Fundo transparente, borda `line`, texto `ink`, `radius-full`, padding `space-2` × `space-3`, estilo `body`.
- Ligado (`aria-pressed="true"`): fundo `accent`, texto `on-accent`. Em hover desligado, fundo `accent-soft`.
- Um detalhe secundário (o tamanho do contexto, a contagem) vai num `pg-chip__meta` em `ink-muted`.
- O consumidor fornece o rótulo e o estado `aria-pressed`. Use chips para escolhas que cabem numa linha; para listas longas de modelos, um menu.
- Não use chip como botão de ação ("Enviar" é `Button`).

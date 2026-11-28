# Badge

Uma ou duas palavras de estado ao lado de um nome: NOVO, LOCAL, DESATIVADO.

- Estilo `caption` (11px, 500, 0,02em), padding 2px × `space-2`, `radius-full`.
- NOVO (`pg-badge--new`): fundo `accent`, texto `on-accent`. É o único selo colorido.
- Os outros: fundo `sidebar`, texto `ink-muted`.
- O consumidor fornece a palavra em maiúsculas. Não use selo para números que mudam; isso é `StatusPill` ou a contagem da `Sidebar`.

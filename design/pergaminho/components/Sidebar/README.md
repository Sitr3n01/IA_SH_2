# Sidebar

A barra lateral fixa: a marca, os modos (Chat, Agente, Memória) e as conversas recentes.

- Largura `sidebar-width`, fundo `sidebar`, padding `space-3`, itens a `space-1` um do outro.
- Marca: o nome "IA_SH_2" em `sans` 500 a 16px, em `ink`. Não há logotipo.
- Rótulo de seção (`pg-nav__label`): estilo `small`, `ink-muted`, sem fundo nem borda.
- Item (`pg-nav__item`): ícone de 16px + rótulo em `body`, `ink-muted`, `radius-md`. Hover: fundo `accent-soft`, texto `ink`. Atual (`aria-current="page"`): fundo `accent`, texto `on-accent`.
- Uma contagem à direita (`pg-nav__count`, estilo `caption`) mostra a fila do modo.
- O consumidor fornece os itens, qual é o atual e as contagens. Títulos de conversa longos são cortados com reticências pelo app, nunca quebrados em duas linhas.

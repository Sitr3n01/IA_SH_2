# ToolCall

Uma ação do agente na linha do tempo: o que ele fez ou está fazendo, de que tipo e como terminou.

- Fundo `canvas-raised`, borda `line`, `radius-lg`. Cabeçalho com padding `space-3` × `space-4`: ícone do tipo (ler, editar, terminal), título em `mono` e o estado à direita.
- Estados, sempre com ícone e palavra: Em andamento (`ink-muted`), Concluída (`ink-muted` com visto), Falhou (`danger` com ×). Não há verde.
- Corpo opcional, separado por `line`: diff ou saída do comando em `mono`, rolando na horizontal dentro do bloco. No diff, adição em fundo `accent-soft` e remoção em `danger-soft`, sempre com o texto em `ink` e o sinal + ou −.
- O consumidor fornece o tipo, o título exato (o comando ou o caminho) e o estado vindos do motor, e o corpo quando houver.
- Bloco recolhido por padrão quando concluído; aberto quando falhou.

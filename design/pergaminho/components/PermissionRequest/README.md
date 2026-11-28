# PermissionRequest

O pedido do agente para editar, rodar um comando ou acessar a rede: o app nunca aprova sozinho.

- Fundo `canvas-raised`, borda `control-edge` (precisa ser vista), `radius-lg`, padding `space-4`, filhos a `space-3`.
- Título (`body-medium`, `ink`) com o ícone do tipo; abaixo, quem pede (motor, modelo, pasta) em `small`, `ink-muted`.
- O que vai acontecer, por inteiro: o comando ou o diff em `mono`, numa caixa `canvas` com borda `line`. Nunca resuma nem corte o comando.
- Se a ação apaga, sobrescreve, sai do workspace ou acessa a rede, uma faixa `pg-ask__risk` (`danger-soft`, ícone em `danger`) explica em palavras.
- Escolhas, nesta ordem e com estes rótulos: **Permitir uma vez** (cheio), **Sempre para este comando** (fantasma, só quando o motor oferecer), **Negar** (fantasma). Não ponha foco automático em Permitir: Enter não aprova.
- O consumidor fornece o pedido do motor (tipo, título, conteúdo, opções do ACP) e devolve a opção escolhida pelo `kind`, nunca pela posição.

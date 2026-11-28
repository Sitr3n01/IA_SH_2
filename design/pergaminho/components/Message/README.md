# Message

Uma mensagem da conversa: a da pessoa num balão discreto à direita, a do modelo em texto corrido sobre o fundo.

- Pessoa (`pg-msg--user`): fundo `sidebar`, `radius-lg`, padding `space-3` × `space-4`, até 80% da coluna, alinhada à direita.
- Modelo: sem fundo, texto em `body-lg` (`ink`), largura da coluna até `content-max`. Entre mensagens, `space-8`.
- Citações (`pg-cite`): pílula de 18px com o número em `caption` (`ink-muted`), borda `line`. Código em linha: `mono` com fundo `canvas-raised`.
- Links: `ink` com sublinhado em `control-edge`, nunca no acento.
- Metadados (`pg-msg__meta`, estilo `small`, `ink-muted`): modelo, velocidade, contexto usado. Mostre-os sempre: o modelo local muda, e a pessoa precisa saber qual respondeu.
- O consumidor fornece o texto em markdown já renderizado, as citações e os metadados.

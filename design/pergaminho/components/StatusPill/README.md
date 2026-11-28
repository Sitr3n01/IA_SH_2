# StatusPill

Diz, no topo da coluna, quem está usando o servidor local agora e se há algo errado.

- Pílula com borda `line`, fundo `canvas`, texto em `small` (`ink`), ponto de 8px à esquerda.
- Estados: Livre (ponto `ink-muted`); Chat ou Agente ativo (ponto `accent`, com o motor); Ocupado por outro app (ponto `ink-muted`); alerta (fundo `warning-soft`, texto e ponto `warning`: VRAM transbordando, contexto perto do limite); erro (fundo `danger-soft`, texto e ponto `danger`: servidor fora do ar).
- O texto sempre diz o estado; o ponto colorido nunca está sozinho.
- O consumidor fornece o estado e o detalhe vindos do status do servidor (`/api/v1/status`).

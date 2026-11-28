# MemoryRequest

O pedido de um agente para ler partes da sua memória pessoal, com o destino dos dados escrito por extenso.

- Mesma caixa do `PermissionRequest` (`canvas-raised`, borda `control-edge`, `radius-lg`).
- Quem pede e para onde vai: motor, modelo e destino ("modelo local (127.0.0.1)" ou "nuvem (<provedor>)"), em `small`, `ink-muted`.
- Escopos como chips (`Chip`): Perfil, Projetos, Memórias. A pessoa pode desligar um antes de permitir.
- Destino na nuvem: uma faixa `pg-ask__note` (`warning-soft`, ícone em `warning`) diz que os dados saem do computador. Nesse caso não há "Permitir nesta sessão", só "Permitir só desta vez".
- Escolhas: **Permitir nesta sessão** (cheio, só com destino local), **Só desta vez**, **Negar**. Toda resposta fica na auditoria da memória.
- O consumidor fornece o motor, o modelo, o destino, os escopos pedidos e devolve os escopos aprovados.

# App

## Estrutura

```text
D:\tac75-software\
  app\
    crates\
      proto-akko\   pacotes do firmware original, sem acesso a USB
      proto-hmk\    pacotes do firmware novo, sem acesso a USB
      device\       USB, fila de comandos, backup e simulador
      model\        perfis, teclas e unidades
      proto-hmk\    comandos do firmware próprio
      nucleo\       testes da lógica em C do firmware
      ui\           telas e componentes em GPUI
      app\          executável
  firmware\         fork da libhmk
  tac75-specs\      dossiê
  plano\            este plano
```

Até a etapa 2 existem `proto-akko`, `model`, `device` e `tac75` (interface e executável juntos). O `device` tem um driver por firmware (`akko.rs` e `own.rs`), escolhido pelo VID e PID e pela resposta de identidade. Gravação, conferência e cópias são comuns aos dois.

**Dependências principais:** `gpui` e `gpui_platform` 0.3.0, `hidapi` 2.6 com `windows-native`. Os componentes visuais são próprios, porque a aparência precisa seguir o Wootility. A `gpui-base` (sem estilo) entra só se o campo de texto próprio der trabalho demais.

## Três fontes de dados, uma interface

| Fonte | Uso |
|---|---|
| Simulador | Modo demonstração e testes, sem teclado |
| Firmware Akko | `3151:502D` **e** ID 2782 |
| Firmware novo | Identificação própria, a partir da etapa 6 |

A interface pergunta o que a fonte sabe fazer. O que não existe aparece desativado, com o motivo:

| Recurso | Akko | Firmware novo |
|---|---|---|
| Atuação e Rapid Trigger | Sim | Sim |
| Rapid Trigger contínuo | Não encontrado no driver | Sim |
| Deadzone de baixo | Só vale em aperto lento | Sim |
| Escala real de 4,0 mm | Não, escala nominal | Sim |
| Remapear | Sim | Sim |
| SOCD, DKS, Toggle, Tap-Hold | Sim | Sim |
| Gamepad | Não | Sim |
| RGB | Sim | Etapa 8 |

## USB

- Uma única tarefa conversa com o teclado, um comando por vez. A interface nunca toca no USB.
- A profundidade ao vivo chega em outra tarefa e é redesenhada na taxa da tela.
- Ao fechar ou desconectar, o envio de profundidade é desligado.
- Se o driver da Akko estiver aberto, o app avisa: os dois juntos podem misturar respostas.

## Regras de segurança

1. **Lista fechada de comandos.** Só os previstos existem no código. Entrar em atualização (`0x7F`), apagar flash (`0xAC`) e restaurar padrões (`0x01`) ficam de fora.
2. **ID conferido** antes de qualquer comando. Outro modelo com o mesmo USB é recusado.
3. **Cópia antes de gravar**, em arquivo com data.
4. **Reler depois de gravar.** Se diferir, volta ao valor anterior e mostra o erro.
5. **Gravar ao soltar o controle**, não durante o arraste, para poupar a flash.
6. **Desfazer e refazer** para toda edição.
7. O app **não grava firmware** nesta fase. Isso fica em um procedimento separado, por SWD.

## Deadzone no firmware original

O app não vai fingir que funciona. Na tela, a deadzone de baixo mostra: "Neste firmware, só vale em apertos lentos".

O contorno pela estabilidade do RT aparece como opção à parte, com o custo escrito ao lado: o Rapid Trigger do teclado todo fica menos sensível. **Ela só entra depois de testada no seu teclado.** Ainda não foi.

## Testes

- `proto-*`: pacotes comparados com respostas reais já salvas em `tac75-specs/dados/`.
- `device`: simulador que perde o cabo, responde atrasado e devolve valor errado.
- `ui`: capturas das telas comparadas com a referência.

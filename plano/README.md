# Plano: app e firmware próprios para o TAC75 HE

Escrito em 24/12/2026. Base técnica: [dossiê do hardware](../tac75-specs/README.md).

## Objetivo

Um app nativo com a aparência do Wootility e um firmware próprio, para ter nos Lekker Tikken:

- deadzone que vale sempre, inclusive em aperto rápido;
- calibração por tecla, com escala real de 4,0 mm;
- configuração simples;
- nenhum Electron.

## Decisões

| Tema | Decisão | Motivo |
|---|---|---|
| Interface | Rust com GPUI 0.3.0 | Mesma base do Discord Phoenix |
| Aparência | Wootility 5.4.3 como referência fiel | Pedido seu |
| Marca | Nome, logo, ícones e ilustrações próprios | Os da Wooting são deles |
| Firmware | Fork da libhmk para o TAC75 | Já roda nesta placa |
| Configurador do firmware novo | Só o nosso app | Os valores mudam de formato, e o hmkconf deixa de servir |
| Firmware original | Continua suportado pelo app | Dá para usar o app antes de abrir o teclado |
| Licença do firmware | GPL-3.0 | Exigência da libhmk |
| Código do app | Escrito do zero | Alguns projetos de referência são GPL ou não têm licença |

## Etapas

Cada etapa só termina quando o critério passa.

**Situação em 24/12/2026:** etapas 0 a 2 prontas. Na 3, edição, perfis e remapear estão prontos e testados no teclado. A calibração guiada foi usada nas 83 teclas. A 4 começou: posição, folga no fundo, Rapid Trigger, curvas de switch e calibração do fundo passam nos testes no PC; a lógica já está dentro da libhmk, compila para o chip e passa em 15 testes com o binário real em um teclado virtual. O app já fala com ela: lê, grava, remapeia, troca perfil, escolhe switch e calibra, testado contra o binário real no teclado virtual. **As etapas 5 a 7 foram feitas pelo USB**, sem abrir: o firmware próprio está no teclado, hoje na versão 1.05. Faltam medir a curva do Lekker Tikken e a etapa 8 (RGB).

| # | Etapa | Abre o teclado? | Grava nele? | Pronto quando |
|---|---|---|---|---|
| 0 | Preparar o PC e o repositório | Não | Não | Janela GPUI abre e os testes rodam |
| 1 | App em modo demonstração | Não | Não | As telas da etapa conferem com a referência |
| 2 | App lendo o seu teclado | Não | Não | As 83 teclas mostram os mesmos valores do driver da Akko |
| 3 | App editando o firmware original | Não | Configuração | Gravar, reler e restaurar uma tecla dá valores idênticos |
| 4 | Lógica do firmware novo, testada no PC | Não | Não | Todos os testes passam, inclusive com as suas medições |
| 5 | Backup por SWD | **Sim** | Não | Duas leituras de 256 KB idênticas |
| 6 | Primeira gravação: libhmk sem mudanças | **Sim** | **Firmware** | 83 teclas respondem, e o caminho de volta foi testado |
| 7 | Firmware próprio: deadzone e calibração | Talvez | **Firmware** | Teste da tecla D passa em aperto rápido e lento |
| 8 | RGB, Fn e telas restantes | Não | Firmware | Paridade com o uso diário |

As etapas 1 a 3 (app) e a 4 (firmware) não dependem uma da outra.

**Pontos de parada:** as etapas 3, 6 e 7 gravam no teclado. Cada uma começa só com o seu ok.

## Documentos

- [1-app.md](1-app.md): estrutura do app, comunicação e segurança
- [2-interface.md](2-interface.md): telas, medidas e cores tiradas do Wootility
- [3-firmware.md](3-firmware.md): deadzone, calibração, memória e testes
- `referencias/`: capturas do Wootility em modo demo, para uso interno

## Mudança: sem abrir o teclado

O teclado não será aberto. As etapas 5 e 6 deixam de usar SWD e passam a usar o bootloader original pelo USB ([detalhes](../tac75-specs/05-gravacao-e-recuperacao.md)). **Base escolhida: libhmk**, em 24/12/2026. A comparação que levou à escolha:

| | libhmk | 5.02 da Akko modificada |
|---|---|---|
| Fundo fixo e folga | Prontos no PC | A fazer |
| Curva de 4 mm e switches | Prontos no PC | A fazer |
| RGB | **Não tem** | Mantém |
| Fn, perfis e app atual | Prontos | Mantém |
| Gravada pelo USB em um TAC75 | Ninguém relatou | Dois relatos |
| Tamanho da mudança | O firmware inteiro | Poucas funções |

## Riscos

| Risco | Como tratar |
|---|---|
| Perder o firmware 5.03 | Nenhuma gravação antes da etapa 5. Ele não está no servidor oficial |
| Proteção de leitura ligada no chip | Parar. O app para o firmware original continua valendo |
| Placa com revisão diferente das fotos | Conferir a inscrição antes de ligar fios |
| GPUI ainda é pré-1.0 | Travar a versão e isolar a interface do resto |
| Firmware novo travar | SWD ligado na etapa 6, e um segundo teclado à mão |
| Curva dos Lekker Tikken desconhecida | Medir com calços de espessura conhecida |

## O que você precisa providenciar

- **Até a etapa 5:** ST-Link V2, jumpers macho-fêmea e um segundo teclado.
- **Até a etapa 7:** jogo de calibres de lâmina, para medir 1, 2 e 3 mm de verdade.

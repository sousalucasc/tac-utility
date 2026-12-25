# Hardware

## Identificação

| Item | Valor | Origem |
|---|---|---|
| Modelo | Akko TAC75 HE (K0028), ID 2782, `ry5088_akko_tac75he_8k_dm` | [medido] ID, [comunidade] K0028 |
| USB | `3151:502D`, "Akko Keyboard" | [medido] |
| Firmware do seu | 5.03 (`0x0503`) | [medido] |
| Placa nas fotos | `FUN75_(5088-1049)-3M-RGB`, `V0.1-2025_03_03`, `507-1FU75-000`, 1,6 mm | [comunidade] |

Confira a inscrição da sua placa antes de ligar qualquer fio. Outra revisão pode ter outra pinagem.

![Lado com a identificação](imagens/board-revision.jpg)
![Lado do microcontrolador](imagens/board-overview.jpg)

## Microcontrolador (U5)

| Item | Valor |
|---|---|
| Marcação | RY5088 (marca da RongYuan) |
| Silício | Artery AT32F405, LQFP64 |
| Núcleo | Cortex-M4F, até 216 MHz |
| Flash | 256 KB, setores de 2 KB |
| ID lido por SWD | `0x70053242` [comunidade] |
| Cristal Y1 | 12 MHz, valor usado pela libhmk nesta placa |
| USB | OTG_HS com PHY interno, base `0x40040000` [código] |
| ADC | um conversor de 12 bits, 16 canais externos |

## Sensores e matriz

São **83 teclas com um sensor analógico cada** (peças `P##`, encapsulamento de 3 pinos), lidas em 6 linhas por 15 colunas. As 7 posições restantes não têm tecla.

- **Seleção de linha, uma por vez em nível alto:** PC6, PC7, PC8, PC9, PA8, PA9. Não é endereço binário.
- **Colunas (ADC), nesta ordem:** PC0, PC1, PC2, PC3, PA0, PA1, PA2, PA3, PA4, PA5, PA6, PA7, PC4, PC5, PB0.
- **Polaridade:** a leitura **cai** quando a tecla desce.
- **Índice no firmware da Akko:** `coluna × 6 + linha`, começando em 0. A tecla D é PC3 (coluna 3) e PC9 (linha 3): `3 × 6 + 3 = 21`.

A pinagem veio da [comunidade], as entradas do ADC aparecem no [código], e a fórmula acima bate com o mapa do driver nas 83 teclas. A tabela completa está em [dados/matriz-teclas.csv](dados/matriz-teclas.csv).

O repouso das suas teclas, na tabela 255, fica entre cerca de 2640 e 3020 [medido]. Não se sabe se esse valor é ao vivo ou a calibração guardada.

**Modelo do sensor:** não identificado. Para descobrir, é preciso uma foto macro de um `P##`.

## LEDs

- 86 LEDs endereçáveis de 4 terminais em cadeia: 83 das teclas e, no fim, os três brancos. No firmware da Akko, 83 é Caps Lock, 84 é o modo Mac e 85 é a trava da tecla Windows [código].
- Dados em **PA10**, função alternativa 5, saída da **SPI2** via DMA1 [código].
- Buffer de 2064 bytes, ou seja, 86 posições de 24 bytes [código]. Cada bit de cor vira um byte de SPI.
- A codificação `0xC0` (0) e `0xF0` (1), em ordem GRB, está no código da 5.02 [código].
- PB13 em nível alto liga a alimentação dos LEDs: ao dormir, a Akko manda tudo apagado e depois o põe em nível baixo [código].
- O branco máximo da Akko é 254, 169 e 127 em vermelho, verde e azul [código].

## Outros pinos

| Pino | Uso |
|---|---|
| PA11, PA12 | Entradas lidas como um valor de 2 bits. Provavelmente a chave deslizante SW-N1 [suposição] |
| PC13, PC14 | Configurados na inicialização, função não determinada [código] |
| TX1, RX1 | Pontos de teste ao lado do U5, não testados |

## Conectores

![U5, Y1 e J2](imagens/guide-controller.png)

**J2 (depuração SWD)**, contando a partir do furo **quadrado**:

| Furo | Sinal | Situação |
|---:|---|---|
| 1 (quadrado) | Provável 3,3 V, por analogia com o M1 V5 | [plataforma] Deixar vazio |
| 2 | SWDIO | [comunidade] funcionou |
| 3 | SWCLK | [comunidade] funcionou |
| 4 | Desconhecido | Deixar vazio |
| 5 | GND | [comunidade] funcionou, medido por outra pessoa |

J3, J4 e J5 **não** são o SWD. J4 e J5 têm pontos de bateria e USB. U6 é o espaço vazio do rádio: a placa é uma variante só com fio.

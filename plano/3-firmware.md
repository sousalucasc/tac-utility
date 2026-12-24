# Firmware

## Ponto de partida

Fork de `Aliceria/libhmk-for-tac75`, commit `1981617`. Já tem: leitura das 83 teclas, USB de 8 kHz, Rapid Trigger contínuo, SOCD, DKS, Tap-Hold, Toggle, macros, gamepad e calibração automática do fundo.

Faltam para o seu caso:

| Falta | Situação hoje |
|---|---|
| Deadzone de baixo | Não existe |
| Escala em milímetros | 0 a 255 sobre o curso inteiro, passos de cerca de 0,016 mm em 4 mm |
| Curva dos Lekker Tikken | Uma curva genérica para todos |
| Fn e perfis | A versão do TAC75 tem 1 perfil e 1 camada |
| RGB | Não existe |

## Posição da tecla

A profundidade passa a ser um número de 16 bits em **micrômetros**, de 0 a 4000. As configurações são guardadas em centésimos de milímetro.

```text
leitura → filtro → posição entre repouso e fundo → curva do switch → micrômetros
```

O filtro atual dá peso de 1/16 a cada leitura nova. Ele será medido antes de mudar: menos filtro responde mais rápido, mas treme mais.

## Deadzones

```text
base = deadzone de cima
teto = curso − deadzone de baixo

se profundidade ≤ base: posição = 0
se profundidade ≥ teto: posição = teto
senão:                  posição = profundidade
```

O Rapid Trigger usa **só essa posição**. Não há exceção por velocidade.

| Situação, com 4,0 mm de curso, deadzone de baixo 0,30 e soltura 0,20 | Resultado |
|---|---|
| Oscilar entre 3,75 e 4,00 mm | Tecla continua ligada |
| Subir do fundo até 3,55 mm | Continua ligada |
| Subir abaixo de 3,50 mm | Desliga |
| Mesmo teste em 5 ms ou em 2 s | Mesmo resultado |
| Deadzone 0 | Rapid Trigger puro |

Consequência a saber: a soltura no fundo acontece em **deadzone + sensibilidade** (0,30 + 0,20 = 0,50 mm). A alternativa é desligar assim que sair da zona, em 0,30 mm, mas ela é mais sensível a tremor no limite. O plano é começar com a primeira e comparar no uso.

Combinações impossíveis, como atuação dentro da deadzone, são recusadas pelo app e pelo firmware.

**Folga no fundo** é esta mesma deadzone de baixo. Dentro dela o app mostra o curso inteiro (4,00 mm), e o Rapid Trigger usa o teto, sem salto na borda.

## Switches

Cada tecla usa a curva do seu tipo de switch. As 7 curvas da Akko vêm do firmware 5.02. A do Lekker Tikken ainda é estimada: a forma da curva 0, esticada para 4 mm.

## Calibração

**Automática, ao ligar:** repouso medido com o teclado solto, como já é hoje.

**Guiada, pelo app:**
1. Repouso: registra média e ruído de cada tecla.
2. Fundo: você aperta cada tecla algumas vezes, e o app marca as que não chegaram.
3. Resultado: valor final por tecla, com aviso para as que fogem do padrão.
4. Salvar só no fim. Cancelar mantém a anterior.

**O fundo nunca muda durante o uso.** A libhmk e o firmware da Akko empurram o fundo a cada aperto forte, e a tecla parada no fim do curso passa a marcar menos ([por quê](../tac75-specs/04-deadzone-e-calibracao.md)). No nosso, passar do fundo dá o curso inteiro, e só a calibração guiada muda o valor.

Na calibração do fundo, por tecla:
- Só contam leituras paradas. O pico da batida fica de fora.
- São 3 apertos, e vale o mais raso dos completos: assim todos chegam ao fundo.
- Aperto que não passa de 85% do mais fundo é recusado como incompleto.

**Curva dos Lekker Tikken:** medir a leitura em 0, 1, 2, 3 e 4 mm em algumas teclas, com calibres de lâmina, e gerar a tabela. Até lá, a escala é estimada e o app mostra isso.

## Memória

| Área | Uso | Situação |
|---|---|---|
| `0x08000000–0x08004FFF` | Bootloader original | Intocado |
| `0x08005000–0x080051FF` | Cabeçalho | Mantido |
| `0x08005200–0x080257FF` | Nosso firmware | Cerca de 129 KB; a versão base usa 31 KB |
| `0x08028000–0x080377FF` | Configuração e calibração da Akko | **Intocadas** |
| `0x08038000–0x0803FFFF` | Nossa configuração | 32 KB |

Como as áreas da Akko ficam intocadas, voltar ao original exige restaurar o firmware sem perder a calibração antiga.

Uma verificação na compilação impede que o firmware passe de `0x080257FF`.

## RGB (etapa 8)

- Dados em PA10, pela SPI2, com DMA.
- O canal 1 do DMA1 já é do ADC, então os LEDs usam outro.
- 83 LEDs, com a ordem em `tac75-specs/dados/matriz-teclas.csv`.
- A leitura das teclas tem prioridade. O Modo Desempenho desliga os LEDs.
- Falta confirmar o papel do PB13 e o formato exato dos bits.

## Testes no PC (etapa 4)

A lógica de cada tecla vira uma função separada, sem depender do chip, compilada também para Windows.

O código está em `firmware/nucleo` (C), testado por `app/crates/nucleo`.

- Casos da tabela de deadzones, em todas as velocidades.
- **Suas medições como entrada:** os arquivos da tecla D são reproduzidos com deadzone de 0,30 mm. Nenhum aperto pode soltar dentro da zona.
- Ruído simulado no fundo e no repouso.
- Leitura travada, saturada ou fora da faixa.
- Configuração corrompida ou de versão antiga: volta ao padrão sem travar.

## Gravação (etapas 5 a 7)

O procedimento está em [gravação e recuperação](../tac75-specs/05-gravacao-e-recuperacao.md). Em resumo:

1. Conferir a inscrição da placa.
2. Ler os 256 KB duas vezes, comparar e guardar.
3. Compilar a versão base e conferir com o binário publicado.
4. Gravar só a janela do aplicativo.
5. Comparar a flash inteira antes de reiniciar.
6. **Testar a volta ao original** antes de seguir com o firmware novo.

## Aceitação do firmware novo

| Teste | Critério |
|---|---|
| Teclas | 83 de 83, sem acionamento sozinho em 10 minutos parado |
| Tecla D, aperto rápido e lento | Mesmo ponto de soltura, com até 0,05 mm de diferença |
| Oscilar dentro da deadzone | Nenhum desligamento em 100 tentativas |
| Escala | Erro de até 0,10 mm nos calibres de 1, 2 e 3 mm |
| Uso | Um dia de digitação e jogo sem tecla presa |
| Volta | Backup restaurado e conferido |

# Firmware do TAC75 HE

**Em uso em um TAC75 HE desde 24/12/2026**, gravado pelo USB, sem abrir o teclado. Só esse teclado foi testado. A versão atual é a 2.20. O SOCD e o modo digitação só foram testados no teclado virtual. Espaçadores só foram testados no teclado virtual.

| Pasta | Conteúdo |
|---|---|
| `nucleo/` | Lógica das teclas em C: curvas, deadzones, Rapid Trigger e calibração. Testada por `app/crates/nucleo` |
| `libhmk/` | Base: [Aliceria/libhmk-for-tac75](https://github.com/Aliceria/libhmk-for-tac75), commit `1981617`, GPL-3.0, com as mudanças abaixo |
| `testes/` | TAC75 virtual: roda o binário final junto com o bootloader original |

## O que mudou na libhmk

- **Fundo fixo durante o aperto.** Só a calibração guiada e a auto calibração mudam o fundo, sempre com a tecla solta. O original empurra o fundo a cada aperto forte.
- **Auto calibração**, desligada de fábrica. Aprende o fundo com apertos que assentam no mesmo lugar: 4 seguidos se ele estava bem raso, 24 perto do certo e 40 se parecer bem mais raso. Meio aperto não conta, e diferença de até 2,5% fica como está. O aprendido só é salvo com o teclado parado por 30 s. Em gravações de uso real, um fundo errado em até 30% voltou a menos de 3% do certo.
- **Micrômetros** no lugar da escala de 0 a 255, folga no fundo e curva por tecla.
- **Um switch por tecla**, de uma lista de 54, com o curso de cada um, e **espaçador** de 0,05 mm em 0,05 mm. A tecla fica com pelo menos 2 mm de curso.
- **Aproveita a calibração da Akko**, que o bootloader não apaga, até você fazer a guiada.
- **Ruído**: o repouso acompanha a leitura depois que o USB liga, o ruído comum a todas as teclas é descontado, e uma tecla só sai do zero acima de 12 unidades (24 até a 1.04). Por isso, atuação abaixo de uns 0,2 mm aciona por volta desse ponto. Tecla apertada mexe na leitura das vizinhas, e o repouso delas não muda por causa disso.
- **Folga no ponto de atuação.** A tecla aciona no ponto escolhido e só solta 0,1 mm acima dele, ou metade do ponto, se for menor. Até a 1.10 era o mesmo ponto para os dois, e um dedo tremendo ali virava vários toques.
- **Leitura leve em todas as teclas.** Quanto mais o dedo se afasta da última leitura, menos ela é suavizada. O filtro anterior andava 3,9 ms atrás do dedo, medido no teclado em 14 teclas; a leitura leve anda 0,9 ms, e 0,6 ms na linha prioritária. O filtro anterior continua só para o repouso, a calibração e a decisão de que a tecla saiu do lugar. O Rapid Trigger nunca reage a menos que 4 vezes o ruído da tecla.
- **Linha prioritária.** A linha com mais teclas em Rapid Trigger é lida a cada 3 leituras, uns 0,09 ms. As outras ficam em uns 0,23 ms. Sem nenhuma, todas são lidas por igual. No teclado, o ruído dela é igual ao da linha de cima.
- **Sensibilidade até 0,05 mm.** O Rapid Trigger nunca reage a menos que 4 vezes o ruído da tecla, no mínimo 8 unidades. Isso dá 0,05 mm da metade do curso para baixo, e até 0,14 mm perto do topo. Com uma trava menor, os treinos gravados mostraram toques falsos. O Direct Trigger, da 1.06 à 2.10, saiu: a leitura leve em todas as teclas tomou o lugar dele. Tecla gravada nele vale como Rapid Trigger.
- **Calibração com um aperto** por tecla. Aperto raso, abaixo de 3/4 do fundo conhecido, não conta.
- **4 perfis e camada Fn**, com as 83 teclas já no mapa.
- **SOCD.** A base já tinha os pares. Trocar o perfil ou o par solta a tecla que estava no computador, que antes ficava presa. Na regra da mais funda, a primeira tecla só volta a valer com uns 2% do curso de vantagem, para o ruído não trocar as duas sem parar.
- **Trava contra firmware travado** (`guard.c`), explicada abaixo.
- **Luz de uma cor**, com brilho, desligada de fábrica. Fn + L liga e desliga (`light.c`, `leds.c`). A troca é gradual, e nada é enviado aos LEDs com uma tecla em movimento, a não ser que a cor ou um LED branco mude. No máximo, usa a mesma mistura de branco da Akko. Com o computador dormindo, os LEDs ficam sem energia.
- **O repouso acompanha a energia dos LEDs.** Medido no teclado com branco: a luz sobe a leitura de todas as teclas juntas, 34 unidades a 10%, 110 a 50% e 200 a 100%, sem aumentar o ruído. Enquanto a luz muda, ou se mais da metade das teclas sair do lugar de uma vez, a mediana vai inteira para o repouso, e só um aperto de verdade é enviado.
- **Modo digitação**, em Fn + Ctrl direito. Ignora o Rapid Trigger e o SOCD em qualquer perfil, sem mudar os ajustes. Tecla com Rapid Trigger aciona em 1,6 mm, ou no ponto dela se for mais fundo. Não fica salvo: o teclado liga com ele desligado.
- **Três LEDs brancos:** Caps Lock, modo digitação, no lugar do Scroll Lock, e trava da tecla Windows, em Fn + Win.
- **Comandos novos**, de 64 a 74: atualização, aprovação, calibração, profundidade em µm, troca de perfil, sensores sem filtro e luz. O `hmkconf` não serve para este firmware: o formato dos ajustes mudou.

**O que ele não tem:** efeitos de luz, troca WASD e roda do mouse no teclado.

Defeitos da base corrigidos, todos achados pelo teclado virtual:

| Defeito | Efeito |
|---|---|
| Gravação de exatamente 2 bytes perdia o segundo | Ajuste salvo sumia ao desligar |
| Espera infinita pelo USB em `hid_send_reports` | Apertar tecla com o PC dormindo prendia o firmware |
| Filtro arredondava sempre para baixo | A leitura parava até 15 unidades antes do valor ao subir |

## Switches

A lista fica em `tac75-specs/dados/switches.csv`, e `nucleo/gerar_curvas.py` gera dela a tabela do firmware e a do app. O índice fica gravado no teclado: um switch novo entra com o próximo id, e nenhum id muda de dono.

Cada switch usa uma das 7 curvas do firmware da Akko, esticada para o curso dele. Só 7 têm a curva certa (`id` de 1 a 7). Nos outros, os milímetros no meio do curso são estimados. O curso é o publicado pelo fabricante ou por lojas; com `curso_publicado` em 0, é suposto.

O espaçador corta o fim da curva: o fundo calibrado passa a valer como o ponto em que a tecla para. Por isso, é preciso calibrar depois de pôr ou tirar.

## Medido no teclado

| O quê | Valor |
|---|---|
| Leitura, comparada à do firmware da Akko | 87,5%, igual nas 83 teclas |
| Subida depois que o USB liga | Cerca de 30 unidades |
| Ruído comum a todas as teclas | Picos de 20 unidades, uns 0,15 mm no começo do curso |
| Tecla parada no fundo | Varia 4 unidades |
| Curso até o fundo | De 560 a 820 unidades, conforme a tecla |
| Resposta a um comando pelo USB | 0,375 ms, mediana |

A identidade (`COMMAND_FIRMWARE_VERSION`) também diz por que o chip ligou desta vez. "Cão de guarda" significa que o firmware travou.

**Só um programa por vez.** Dois ao mesmo tempo trocam as respostas um do outro. O app usa uma trava para impedir isso.

## Trava

O bootloader original só aceita gravação pelo USB se o aplicativo pedir ou se ele não existir. Um firmware que trava ao ligar não pede nada, e aí só abrindo o teclado.

`guard_boot` é a primeira coisa a rodar. Ela anota cada partida e liga o cão de guarda, que reinicia o chip se ele travar.

| Situação | O que acontece |
|---|---|
| Firmware novo, ainda sem o ok do app | 3 partidas e a próxima abre o modo de atualização |
| Firmware aprovado | 10 partidas ruins seguidas, com menos de 2 s ligado, abrem o modo de atualização |
| Comando `COMMAND_UPDATE_MODE` | Abre o modo de atualização na hora |

**O que a trava não cobre:** um defeito que aconteça antes dela, na inicialização do chip, ou nela mesma. Essa parte vem da base, que já roda em um TAC75, e foi testada aqui com corte de energia em vários pontos.

## Compilar e testar

Ferramentas instaladas em `.ferramentas/`: PlatformIO 6.2.0, com o GCC da Arm 7.2.1 e a plataforma ArteryTek `7313140`.

```powershell
py -3.12 -m venv .ferramentas/venv
.ferramentas/venv/Scripts/python -m pip install platformio==6.2.0 pydantic unicorn
$env:PLATFORMIO_CORE_DIR = "$PWD/.ferramentas/pio"
cd firmware/libhmk
../../.ferramentas/venv/Scripts/python setup.py -k tac75he
../../.ferramentas/venv/Scripts/python -m platformio run -e tac75he
```

`firmware/empacotar.py` gera `pronto/tac75he.bin`, a imagem que o app grava. Rode depois de cada compilação, e compile o app de novo.

`firmware/testes/rodar.sh` roda os testes no binário. Eles precisam do firmware oficial 5.02 em `tac75-specs/firmware-oficial/2782_v502.bin`, que é da Akko e não está aqui.

O app também é testado contra o binário real, por `testes/servidor.py`:

```powershell
cd app
cargo test -p device -- --ignored
```

Da libhmk, este repositório traz só a configuração do TAC75. As outras placas estão no projeto original.

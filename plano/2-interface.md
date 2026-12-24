# Interface

Referência: Wootility 5.4.3, modo demo, janela de 1440 × 900. Medidas em pixels, lidas do CSS da página.

## Estrutura da janela

| Área | Posição e tamanho | Estilo |
|---|---|---|
| Fundo | janela inteira | `#181A1B` |
| Barra de ícones | x 0, largura 80 | `#111213`, itens de 64 × 48, raio 6 |
| Painel de navegação | x 96, y 16, 264 × 868 | `#222426`, raio 8, respiro 16 |
| Conteúdo | x 392, largura 1016 | |
| Barra do perfil | y 16, altura perto de 80 | `#222426`, raio 8 |
| Teclado | centralizado, abaixo da barra | |
| Título da tela | y 454 | 24 px, peso 700, branco |
| Cartões | y 499, três de 328 × 360, vão de 16 | `#222426`, raio 8, respiro 24 |

## Componentes

| Componente | Medida |
|---|---|
| Fonte | Nunito Sans, embutida no app (licença OFL) |
| Texto da navegação | 14 px, peso 600, `#CCD1D6` |
| Título do painel | 16 px, peso 700, `#E8EBED` |
| Título do cartão | 20 px, peso 700, `#E8EBED` |
| Item de navegação | 232 × 40, raio 8, respiro 6 × 16 |
| Item ativo | fundo `#B6C4D2` a 16% |
| Botão principal | altura 40, `#FFD45C`, texto `#333333` 16 px peso 600, raio 6 |
| Botão secundário | altura 32, `#B6C4D2` a 16%, texto `#E8EBED` 14 px, raio 6 |
| Botão desativado | `#AFBDCB` a 8%, texto `#7C848D` |
| Chave liga/desliga | 48 × 24 |
| Campo numérico | 48 × 32, `#111213`, borda `#B6C4D2` a 16%, 12 px, raio 6 |
| Puxador do controle | 16 × 16 |
| Tecla | passo de 48,4 px, corpo de 46,4, raio 3,6, borda `#393D41`, texto 12 px |
| Tecla selecionada | borda amarela |

Ainda a medir na etapa 1: animações, estados de passar o mouse, cor das teclas na tela de atuação e a janela reduzida.

## Adaptação ao TAC75

O demo é de um teclado de 60%, com 5 linhas. O seu tem 6 linhas e 83 teclas. Para o teclado ocupar a mesma altura, o passo da tecla cai para **40 px** nesta janela. O desenho físico sai do mapa do dossiê.

## Telas

| Wootility | No nosso app | Etapa | Referência |
|---|---|---:|---|
| Configurações rápidas | Atuação, Rapid Trigger e Modo Desempenho | 1 | [01](referencias/01-configuracoes-rapidas.jpg) |
| Ponto de Atuação | Igual, com profundidade ao vivo e **deadzones** | 1 | [02](referencias/02-ponto-de-atuacao.jpg) |
| Rapid Trigger | Igual, com sensibilidade separada e contínuo | 1 | [03](referencias/03-rapid-trigger.jpg) |
| Switch Selector | Escolha do switch e **calibração guiada** | 1 | [10](referencias/10-seletor-de-switch.jpg) |
| Meus perfis | 4 perfis, importar e exportar | 3 | [08](referencias/08-perfis.jpg) |
| Remapear | Camadas e lista de teclas | 3 | [05](referencias/05-remapear.jpg) |
| Teclas Avançadas | SOCD, DKS, Toggle, Tap-Hold | 8 | [06](referencias/06-teclas-avancadas.jpg) |
| Definições de RGB | Efeitos e cores por tecla | 8 | [04](referencias/04-rgb.jpg) |
| Gamepad | Só com o firmware novo | 8 | [07](referencias/07-gamepad.jpg) |
| Configurações | Diagnóstico; o backup vem com a edição | 2 e 3 | [09](referencias/09-configuracoes.jpg) |

O Wootility não mostra um ajuste de deadzone nas telas que vi. O nosso entra na tela de Ponto de Atuação, com o mesmo estilo de cartão.

O perfil vinculado a aplicativos, que exige um serviço em segundo plano, fica fora desta versão.

## O que é próprio

Nome do app (provisório: **TAC75 Config**), logo, ícones, desenho do switch e do teclado. "Tachyon", "Rappy Snappy" e "Snappy Tappy" são nomes da Wooting: usamos "Modo Desempenho", "Prioridade por profundidade" e "SOCD".

## Critério visual

Captura do app ao lado da referência, na mesma janela: posições e tamanhos com até 2 px de diferença e cores iguais, exceto no teclado e nos itens próprios.

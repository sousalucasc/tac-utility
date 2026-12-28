<div align="center">

<img src="app/assets/icon/icon.svg" width="92" alt="">

# TEC

**TAC Enhanced Control**

Um configurador rápido e nativo para o **Akko TAC75 HE**, com um firmware próprio opcional.<br>
Feito em Rust. Sem Electron.

[![Versão](https://img.shields.io/github/v/release/sousalucasc/tac-utility?style=flat-square&label=vers%C3%A3o&labelColor=181A1B&color=FFD45C)](https://github.com/sousalucasc/tac-utility/releases/latest)
![Windows 10 e 11](https://img.shields.io/badge/Windows-10%20%7C%2011-3B82F6?style=flat-square&labelColor=181A1B)
![Rust e GPUI](https://img.shields.io/badge/Rust-GPUI-63B79F?style=flat-square&labelColor=181A1B)
![Firmware em GPL-3.0](https://img.shields.io/badge/firmware-GPL--3.0-7C848D?style=flat-square&labelColor=181A1B)

**[Baixar](https://github.com/sousalucasc/tac-utility/releases/latest)** ·
[Recursos](#recursos) ·
[Como começar](#como-começar) ·
[Riscos](#riscos) ·
[English](README.md)

<img src="imagens/pt/demo.gif" width="900" alt="Selecionando duas teclas, vendo o movimento ao vivo e ligando o RT Contínuo">

</div>

> [!CAUTION]
> **O firmware próprio pode inutilizar o teclado.** Ele apaga o firmware da Akko e foi testado em **um único teclado**. No pior caso, a recuperação exige abrir o teclado e usar um gravador SWD. Leia os [riscos](#riscos) antes.
>
> **Você não precisa dele para usar o app.** O TEC também funciona com o firmware original da Akko.

## Recursos

<table>
<tr>
<td width="50%" valign="top">

### Controle por tecla
Ponto de atuação, Rapid Trigger e deadzones em cada tecla. O visualizador mostra a atuação, as duas deadzones e a tecla se mexendo, ao vivo.

</td>
<td width="50%" valign="top">

### Dá para desfazer
<kbd>Ctrl</kbd>+<kbd>Z</kbd> vale para tudo o que você edita. O TEC copia seus ajustes antes da primeira gravação e confere o teclado depois de cada uma.

</td>
</tr>
<tr>
<td valign="top">

### Switches misturados
Escolha o switch de cada tecla em uma lista de 54 e informe espaçadores em passos de 0,05 mm. *Firmware próprio.*

</td>
<td valign="top">

### Quatro perfis
Troque direto no teclado, por atalho. Exporte e importe em arquivo, e remapeie as duas camadas, inclusive a Fn.

</td>
</tr>
<tr>
<td valign="top">

### Luz
Uma cor para todas as teclas, com brilho. O teclado acompanha enquanto você arrasta, e <kbd>Fn</kbd>+<kbd>L</kbd> liga e desliga. *Firmware próprio.*

</td>
<td valign="top">

### Trava do Windows
<kbd>Fn</kbd>+<kbd>Win</kbd> trava a tecla Windows enquanto você joga. Os LEDs brancos mostram o Caps Lock, o modo digitação e a trava. *Firmware próprio.*

</td>
</tr>
</table>

<p align="center"><img src="imagens/pt/rgb.png" width="820" alt="Tela Definições de RGB, com todas as teclas em roxo"></p>

| Seletor de switches | Remapear |
|:---:|:---:|
| <img src="imagens/pt/switches.png" alt="Seletor de switches, com um diferente por tecla"> | <img src="imagens/pt/remapear.png" alt="Tela Remapear"> |

### Firmware da Akko ou próprio?

| | Akko | Próprio |
|---|:---:|:---:|
| Ponto de atuação e Rapid Trigger por tecla | ✅ | ✅ |
| Deadzone no topo | ✅ | ✅ |
| Quatro perfis, com exportar e importar | ✅ | ✅ |
| Remapear, com a camada Fn | ✅ | ✅ |
| Profundidade ao vivo | ✅ | ✅ |
| Calibração guiada | ✅ | Um aperto por tecla |
| Auto calibração, aprendida no uso | ❌ | ✅ |
| Leitura que acompanha o dedo rápido | – | ✅ |
| Deadzone no fundo | Só em apertos lentos | **Em qualquer velocidade** |
| Rapid Trigger contínuo | ❌ | ✅ |
| Switch diferente por tecla, com espaçador | ❌ | ✅ |
| Snap Tap (SOCD) | Existe, mas o TEC não configura | ✅ |
| Modo digitação | ❌ | ✅ |
| Luzes (RGB) | Funcionam, mas o TEC não configura | Uma cor e o brilho, sem efeitos. Fn + L liga e desliga |
| Trava da tecla Windows | ✅ | ✅ |
| Troca WASD/setas, roda do mouse | ✅ | ❌ |

<div align="center">
<img src="imagens/pt/rapid.png" width="820" alt="Tela Rapid Trigger, com o RT Contínuo ligado em B, N e M">
</div>

## Velocidade

O firmware 2.0 suaviza menos os sensores quando o dedo é rápido, e lê mais vezes a linha com as suas teclas em Rapid Trigger. Quanto a leitura anda atrás do dedo, medido em um teclado de verdade:

| | Antes | Firmware 2.0 |
|---|:---:|:---:|
| Linha com teclas em Rapid Trigger | 3,9 ms | **0,6 ms** |
| Outra linha medida | 3,9 ms | **0,9 ms** |

Não há nada para ligar: o teclado escolhe a linha sozinho.

Desde o firmware 2.20, a atuação e o Rapid Trigger vão até 0,05 mm. Em cerca de 2.800 toques gravados, 0,05 mm não criou nenhum toque falso a mais que 0,10 mm. No começo do curso, o ruído do sensor ainda é o limite, em cerca de 0,1 mm.

## Snap Tap (SOCD)

Junta duas teclas opostas, como A e D. Com as duas apertadas, o teclado envia só uma, e você muda de lado sem precisar soltar a primeira. Precisa do firmware 2.20.

Na tela **Teclas Avançadas**, clique em duas teclas, ou use o botão que cria A + D e W + S. Cada par tem a sua regra: a última apertada, a mais funda, sempre a mesma, ou nenhuma. Os pares são de cada perfil, que começa sem nenhum.

<div align="center">
<img src="imagens/pt/pares.png" width="820" alt="Tela Teclas Avançadas, com os pares A + D, W + S e das setas">
</div>

> [!WARNING]
> Os servidores oficiais do CS2 expulsam quem usa, e as regras do osu! não permitem. Veja a regra de cada jogo e deixe os pares em um perfil só para ele.

## Modo digitação

<kbd>Fn</kbd>+<kbd>R-Ctrl</kbd> desliga o Rapid Trigger e o Snap Tap em todas as teclas, para quando você sai do jogo e vai escrever. O LED do Scroll Lock fica aceso enquanto isso. Aperte de novo e o perfil volta como estava: nada nele muda. As teclas com Rapid Trigger acionam em 1,6 mm ou mais fundo nesse modo, para o dedo apoiado não digitar. O teclado sempre liga com ele desligado. Precisa do firmware 2.20.

## Como começar

1. Baixe o `TEC-…-windows-x64.zip` na **[versão mais recente](https://github.com/sousalucasc/tac-utility/releases/latest)** e extraia.
2. Feche o Akko Cloud Driver, também na bandeja do Windows.
3. Abra o `tec.exe`. Não precisa instalar nada.

Sem teclado conectado, o TEC abre em modo demonstração, então dá para olhar tudo antes. Ele abre em inglês; o português fica em **Settings > General settings**.

<details>
<summary><b>Instalar o firmware próprio</b> (opcional)</summary>

<br>

**Leia os [riscos](#riscos) antes de começar.** Depois:

1. Exporte os quatro perfis, em **Meus perfis**. O app só traz de volta o ativo.
2. Deixe um só TAC75 HE conectado, pelo cabo, direto no PC.
3. Tenha outro teclado ou o mouse à mão. Este para de digitar durante a gravação.
4. Garanta que o PC não vai desligar nem dormir.
5. Vá em **Ajustes > Firmware** e siga os passos. **Não tire o cabo nem feche o app.**
6. No fim, volte aos ajustes da cópia e faça a calibração guiada.

Já usa o firmware próprio? A atualização mantém ajustes, perfis e calibração.

<div align="center">
<img src="imagens/pt/firmware.png" width="760" alt="Aviso mostrado antes de gravar o firmware">
</div>

</details>

## Riscos

### Usar o app

| | |
|---|---|
| 🟢 **Abrir e olhar** | Não grava nada |
| 🟢 **Mudar ajustes, perfis e teclas** | Dá para desfazer. Uma cópia vai para `Documentos\TEC\copias` e, se uma gravação não bater, os valores anteriores voltam |
| 🟡 **Calibrar com o firmware da Akko** | **Não dá para desfazer.** A calibração antiga é substituída. Se ficar ruim, calibre de novo |
| 🔴 **Instalar o firmware próprio** | Pode inutilizar o teclado. Veja abaixo |

### Instalar o firmware próprio

| Risco | O que significa |
|---|---|
| **O firmware da Akko é apagado** | Isso acontece antes de o novo ser enviado, e não dá para copiar o original antes |
| **Não há como voltar para a 5.03** | A Akko não a publica. A única volta é para a 5.02 oficial |
| **A volta para a 5.02 nunca foi testada em um teclado de verdade** | Só em um simulado, com o bootloader original rodando. O TEC baixa a 5.02 do servidor da Akko e a guarda no PC antes de apagar qualquer coisa |
| **Foi testado em um único teclado** | Um TAC75 HE que estava na 5.03. O TEC recusa placa ou versão da Akko que não reconhece, mas não enxerga tudo |
| **Pode exigir abrir o teclado** | Uma trava devolve o teclado ao modo de atualização se o firmware falhar, mas ela não cobre um defeito que aconteça antes dela. Aí, só com um gravador SWD |
| **Os quatro perfis são apagados** | O app copia e traz de volta **só o ativo** |
| **A garantia pode não cobrir** | É um firmware não oficial |
| **O software da Akko deixa de servir** | O firmware próprio só conversa com o TEC |

> [!WARNING]
> **Não instale se** o teclado não for um **Akko TAC75 HE** com USB `3151:502D` e ID `2782`, mesmo que pareça igual; se este for o seu único teclado; ou se você não aceitar a chance de ficar sem ele.

> [!IMPORTANT]
> **O TAC75 HE é vendido com duas placas diferentes, iguais por fora.** O firmware próprio é só para a de USB `3151:502D`. O TEC distingue sozinho. Sem ligar o teclado, o número de série na etiqueta de baixo dá uma pista: a página de downloads da Akko, segundo relatos, usa esta placa para os números com os cinco últimos dígitos **até 32000**.

**O que o TEC faz para reduzir o risco:** antes de apagar o firmware da Akko, confere o USB, o ID do modelo, a versão (5.02 ou 5.03) e a posição das 83 teclas, e recusa se algo for diferente. Também guarda a 5.02 da Akko no PC, copia o perfil ativo, envia o firmware em blocos que o próprio teclado confere e só o aprova se os sensores baterem. O botão de confirmar fica travado por cinco segundos, para dar tempo de ler o aviso. Isso diminui o risco, mas não o elimina.

### Se algo der errado

| O que aconteceu | O que fazer |
|---|---|
| A gravação parou no meio | O teclado fica em modo de atualização e não digita. Abra o TEC e grave de novo |
| Gravou, mas o teclado não responde | Tire e ponha o cabo, até 4 vezes. Ele deve voltar sozinho para o modo de atualização |
| Não aparece em modo nenhum | Só abrindo o teclado, com SWD. Veja [gravação e recuperação](tac75-specs/05-gravacao-e-recuperacao.md) |

**Nunca** grave na região do bootloader (`0x08000000` a `0x08004FFF`) nem apague o chip inteiro. Sem o bootloader, não há recuperação pelo USB.

## Bom saber

- **Um programa por vez.** Outro programa falando com o teclado pode trocar as respostas.
- **Os milímetros são estimados.** As curvas dos switches não foram medidas com instrumento, e em 11 modelos até o curso é suposto.
- **Trocou um switch ou um espaçador?** Calibre essas teclas de novo, ou ligue a **Auto calibração** em **Ajustes > Calibração** e continue digitando: pode levar uns 40 apertos completos por tecla. Até lá, a profundidade delas fica errada.
- **Atuação muito rasa:** no firmware próprio, abaixo de uns 0,2 mm a tecla aciona por volta desse ponto, por causa do filtro de ruído. Com valores assim, encostar de leve já conta como aperto.
- **SmartScreen:** o executável não é assinado, então o Windows pode avisar. Baixe só da [página de versões](https://github.com/sousalucasc/tac-utility/releases) e confira o SHA-256.
- **Veio do TAC75 Config?** É o mesmo app, com nome novo. O TEC leva seus perfis e cópias para a pasta dele na primeira vez que abre.

## Compilar

Precisa do Rust estável e do Visual Studio Build Tools, com C++ e o SDK do Windows.

```powershell
cd app
cargo run --release -p tac75
```

| Pasta | Conteúdo |
|---|---|
| [`app/`](app/README.md) | O app, em Rust e GPUI |
| [`firmware/`](firmware/README.md) | O firmware próprio, um TAC75 virtual que roda os testes dele e como compilar |
| [`tac75-specs/`](tac75-specs/) | O que se sabe do hardware e do protocolo USB |

## Licenças e créditos

- **Firmware:** GPL-3.0, baseado na [libhmk](https://github.com/peppapighs/libhmk) e no [port para o TAC75](https://github.com/Aliceria/libhmk-for-tac75).
- **Fonte:** Nunito Sans, sob a SIL Open Font License.
- **App:** ainda sem licença definida.

<div align="center">
<br>
<sub>Projeto independente, sem ligação com a Akko nem com a Wooting. Fornecido como está, sem garantia. <b>Use por sua conta e risco.</b></sub>
</div>

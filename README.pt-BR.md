# TAC75 Config

[English](README.md) · **Português**

App para configurar o **Akko TAC75 HE** no Windows, em Rust e sem Electron, com um **firmware próprio opcional**.

**[Baixar a versão mais recente](https://github.com/sousalucasc/tac75-config/releases/latest)** · Windows 10 ou 11 de 64 bits, sem instalar

![Configurações rápidas, com a profundidade ao vivo](imagens/pt/rapidas.png)

> [!CAUTION]
> **Instalar o firmware próprio pode inutilizar o teclado.** Ele apaga o firmware da Akko, foi testado em **um único teclado** e, no pior caso, a recuperação exige abrir o teclado e usar um gravador SWD. Leia [Riscos](#riscos) antes.
>
> O app também funciona com o firmware original da Akko. Se você só quer mudar ajustes, **não precisa instalar firmware nenhum**.

## O que faz

| | Firmware da Akko | Firmware próprio |
|---|:---:|:---:|
| Ponto de atuação e Rapid Trigger por tecla | ✅ | ✅ |
| Deadzone no topo | ✅ | ✅ |
| Deadzone no fundo | Só em apertos lentos | Em qualquer velocidade |
| Quatro perfis, com exportar e importar | ✅ | ✅ |
| Remapear, com a camada Fn | ✅ | ✅ |
| Profundidade ao vivo | ✅ | ✅ |
| Calibração guiada | ✅ | Um aperto por tecla |
| Switch diferente por tecla, com espaçador | ❌ | ✅ (a partir da 1.04) |
| Luzes (RGB) | Continuam, mas o app não configura | ❌ |
| Trava da tecla Windows, troca WASD/setas, roda do mouse | ✅ | ❌ |

O app abre em inglês. Para usar em português, vá em **Settings > General settings**.

## Riscos

### O que é seguro

- **Abrir o app e olhar** não grava nada. Sem teclado, ele abre em modo demonstração.
- **Mudar ajustes, perfis e teclas** pode ser desfeito. Antes da primeira gravação de cada conexão, o app salva uma cópia em `Documentos\TAC75 Config\copias`. Depois de gravar, ele relê e, se algo não bater, volta aos valores anteriores.

### ⚠️ Calibrar com o firmware da Akko

**Não dá para desfazer.** A calibração antiga é substituída, e o teclado não aceita a cópia de volta. Se ficar ruim, a saída é calibrar de novo.

### 🛑 Instalar o firmware próprio

| Risco | O que significa |
|---|---|
| **O firmware da Akko é apagado** | Isso acontece antes de o novo ser enviado, e não dá para copiar o original antes |
| **Não há como voltar para a 5.03** | A Akko não a publica. A única volta possível é para a 5.02 oficial |
| **A volta para a 5.02 não foi testada por este projeto em um teclado de verdade** | Só em um teclado simulado. Você também precisa conseguir o arquivo da 5.02: ele é da Akko e não está aqui |
| **Foi testado em um único teclado** | Um TAC75 HE que estava na 5.03. Outra revisão da placa pode ter sensores em outro lugar |
| **Pode exigir abrir o teclado** | Há uma trava que devolve o teclado ao modo de atualização se o firmware falhar. Ela não cobre um defeito que aconteça antes dela, logo ao ligar. Nesse caso, só com um gravador SWD |
| **Os quatro perfis são apagados** | O app salva e sabe trazer de volta **só o perfil ativo**. Exporte os outros três antes, em Meus perfis |
| **A garantia pode não cobrir** | É um firmware não oficial |
| **O software da Akko deixa de servir** | O firmware próprio só conversa com este app |

**Não instale se:**

- o teclado não for um **Akko TAC75 HE** com USB `3151:502D` e ID `2782`, mesmo que seja parecido;
- este for o seu único teclado;
- você não aceitar a chance de ficar sem ele.

**Antes de instalar:**

1. Exporte os quatro perfis, em Meus perfis.
2. Feche o Akko Cloud Driver, também na bandeja do Windows.
3. Deixe um só TAC75 HE conectado, direto no PC, pelo cabo.
4. Tenha outro teclado à mão. Este para de digitar durante a gravação.
5. Use um PC que não vá desligar ou dormir no meio.

**Durante a gravação, não tire o cabo e não feche o app.**

**O que o app faz para reduzir o risco:** confere a posição dos sensores antes de apagar, copia o perfil ativo, envia em blocos conferidos pelo próprio teclado e só aprova o firmware novo se os sensores baterem. Isso diminui o risco, mas não o elimina.

### Se algo der errado

| O que aconteceu | O que fazer |
|---|---|
| A gravação parou no meio | O teclado fica em modo de atualização e não digita. Abra o app e grave de novo |
| Gravou, mas o teclado não responde | Tire e ponha o cabo, até 4 vezes. Ele deve voltar sozinho para o modo de atualização |
| Não aparece em modo nenhum | Só abrindo o teclado, com SWD. Veja [gravação e recuperação](tac75-specs/05-gravacao-e-recuperacao.md) |

**Nunca** grave na região do bootloader (`0x08000000` a `0x08004FFF`), nem apague o chip inteiro. Sem o bootloader, não há recuperação pelo USB.

### Durante o uso

- **Um programa por vez.** Outro programa falando com o teclado ao mesmo tempo pode trocar as respostas e mostrar valores errados.
- **Os milímetros são estimados.** As curvas dos switches não foram medidas com instrumento, e em 11 modelos até o curso é suposto.
- **Trocou um switch ou mexeu em espaçador?** Calibre essas teclas de novo. Até lá, a profundidade sai errada.
- **Atuação muito rasa:** no firmware próprio, abaixo de uns 0,2 mm (0,4 mm até a versão 1.04) a tecla aciona por volta desse ponto, por causa do filtro de ruído. Com valores assim, encostar de leve já conta como aperto.
- **O executável não é assinado.** O Windows pode mostrar um aviso do SmartScreen. Baixe só da [página de versões](https://github.com/sousalucasc/tac75-config/releases) e confira o SHA-256.

**Use por sua conta e risco.** O projeto é fornecido como está, sem garantia de nenhum tipo.

## Telas

**Seletor de switches**, com um diferente por tecla:

![Seletor de switches](imagens/pt/switches.png)

| Remapear | Aviso antes de gravar o firmware |
|---|---|
| ![Remapear](imagens/pt/remapear.png) | ![Aviso antes de gravar](imagens/pt/firmware.png) |

## Compilar

Precisa do Rust estável e do Visual Studio Build Tools, com C++ e o SDK do Windows.

```powershell
cd app
cargo run --release -p tac75
```

## Pastas

| Pasta | Conteúdo |
|---|---|
| [`app/`](app/README.md) | O app, em Rust e GPUI |
| [`firmware/`](firmware/README.md) | O firmware próprio, os testes e como compilar |
| [`tac75-specs/`](tac75-specs/) | O que se sabe do hardware e do protocolo |

## Licenças e créditos

- **Firmware:** GPL-3.0, baseado na [libhmk](https://github.com/peppapighs/libhmk) e no [port para o TAC75](https://github.com/Aliceria/libhmk-for-tac75).
- **Fonte Nunito Sans:** SIL Open Font License.
- **App:** ainda sem licença definida.

Projeto independente, sem ligação com a Akko nem com a Wooting.

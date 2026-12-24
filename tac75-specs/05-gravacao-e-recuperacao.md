# Gravação e recuperação

**Nada disto foi feito no seu teclado.** O procedimento vem de outra pessoa com a placa V0.1. O guia dela está em `repos/Aliceria_tac75modding/docs/`.

## Antes de tudo: backup

O 5.03 não está no servidor oficial, e a calibração é única. O backup precisa ser feito por **SWD**, com o firmware original ainda no teclado.

Material: um ST-Link V2 e três jumpers macho-fêmea.

| ST-Link | J2 |
|---|---|
| GND | 5 |
| SWCLK | 3 |
| SWDIO | 2 |

![Ligação](imagens/wiring.svg)

1. Conferir se a inscrição da placa é a mesma das fotos.
2. Ligar os fios com **os dois cabos USB desconectados**. O teclado é alimentado pelo próprio cabo. Não ligar 3,3 V, 5 V nem RST do ST-Link.
3. Ler os 256 KB **duas vezes** e comparar os SHA-256.
4. Guardar cópias em dois lugares e não publicar.

**Parar se a leitura for negada.** Remover a proteção apaga o chip inteiro. O estado da proteção no seu teclado é desconhecido.

## Regras

- Nunca gravar em `0x08000000–0x08004FFF`.
- Nunca usar "mass erase" nem mexer nos option bytes.
- Pacotes com cabeçalho começam em `0x08005000`, e o código em `0x08005200`.
- Não gravar firmware de outro ID, mesmo que o cabeçalho seja igual.
- Não usar `7F 55 AA 55 AA` como teste: ele apaga o aplicativo.
- Ter um segundo teclado à mão.

## Se algo der errado

| Situação | Saída |
|---|---|
| Aplicativo quebrado, SWD funciona | Restaurar o backup por SWD |
| Aplicativo apagado, bootloader intacto | Atualizador do fabricante, em modo de atualização. Não demonstrado no TAC75 |
| Bootloader danificado | SWD, ou DFU da ROM pelo BOOT0. **O ponto do BOOT0 nesta placa não foi localizado** |

A restauração completa para o original ainda não foi demonstrada em hardware pelo autor do guia, só simulada.

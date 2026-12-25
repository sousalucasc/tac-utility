# Gravação e recuperação

## Pelo USB, sem abrir

O usuário não vai abrir o teclado. Este passa a ser o caminho principal; o SWD, abaixo, fica como referência.

**Já feito em TAC75 HE:** dois projetos gravaram a 5.02 modificada pelo bootloader original, e um deles descreve a volta à 5.02 oficial ([L30k](https://github.com/L30k), `YaBulochka/akko-tac75-he-openrgb`). Os dois partiram da 5.02. Em 24/12/2026, **este teclado fez isso partindo da 5.03, com a libhmk**: entrou em atualização em 2 s e voltou em 12 s.

Conferido no código da 5.02 deste modelo:

- O bootloader fica em atualização se `0x08004800` tiver `0x55AA55AA` ou se faltar `AT32F405 8KMKB` em `0x08005000`. Senão, salta para o aplicativo, **mesmo que ele esteja quebrado**.
- Entrar em atualização apaga o aplicativo antes de receber o novo. Não há como voltar atrás no meio.
- O comando `7F` apaga ajustes, perfis e mapas (`0x08028000` e `0x08033800` a `0x080377FF`). **Não apaga a calibração** nem o tipo de switch (`0x08032000` a `0x080337FF`).
- Se a transferência falhar, o teclado fica em atualização e aceita tentar de novo.

### A placa deste teclado

Conferido pelo USB em 24/12/2026, sem abrir:

| Evidência | Resultado |
|---|---|
| Pinos na 5.02 oficial [código] | 15 entradas e 6 linhas iguais às da libhmk do TAC75, na mesma ordem |
| Posições sem tecla [medido] | As mesmas 7 da placa V0.1: índices 10, 11, 29, 35, 47, 53 e 75 |
| Repouso das 83 teclas [medido] | 2598 a 3021, com ruído de até 3 unidades |
| Memória da 5.03 [medido] | Tabelas nos mesmos endereços da 5.02 |

Isso é forte, mas não é prova: a inscrição da placa não foi vista. Por isso o gravador confere de novo os sensores depois de gravar. Se eles não baterem, o firmware não é aprovado, e o teclado volta sozinho para atualização.

### O gravador

Fica no app, em Ajustes, Firmware (`app/crates/device/src/update.rs`).

1. Recusa se houver programa da Akko aberto ou mais de um teclado. Partindo da Akko, confere o ID 2782, a versão (5.02 ou 5.03), as marcas da calibração e as 126 posições dela: 83 com tecla e 43 vazias. Até aqui nada muda.
1. Baixa a 5.02 do servidor da Akko, se ainda não estiver no PC, e confere o SHA-256. Sem ela, não continua.
1. Se o teclado já estiver em atualização, só grava com a confirmação do usuário: o bootloader não diz o modelo, e dezenas de teclados da plataforma usam o mesmo `3151:502A`.
2. Copia a memória de ajustes e a calibração para `Documentos/TEC/copias/memoria`.
3. Pede atualização. **O firmware antigo é apagado aqui.**
4. Envia blocos de 64 bytes, com até 3 tentativas. O bootloader relê cada bloco e confere a soma.
5. Espera o teclado voltar, confere os sensores e aprova.

Os passos de gravação foram testados com o bootloader original rodando inteiro no teclado virtual, com falhas no meio. Depois, foram usados no teclado de verdade, várias vezes, sem falha de gravação. **Não testado no teclado:** a volta à 5.02. No virtual, o bootloader original a grava por cima da nossa, igual ao arquivo oficial, com a calibração intacta.

### Copiar a memória pelo USB

`8B id página` e `8A perfil FF página` não conferem limites e leem a flash de `0x08028800` até o fim, com a calibração. O programa, abaixo disso, fica fora do alcance. Só leitura: não existe comando para devolver a calibração.

**O que se perde sem abrir:** a 5.03. Ela não está no servidor e não dá para copiá-la pelo USB. A volta possível é para a **5.02 oficial**.

**Risco que sobra:** um firmware que trave antes da trava rodar, ou nela mesma. Nesse caso, só abrindo. Ver [firmware/README.md](../firmware/README.md).

## Por SWD, abrindo o teclado

**Nada do que vem a seguir foi feito neste teclado.** O procedimento vem de outra pessoa com a placa V0.1. O guia dela está em [Aliceria/tac75modding](https://github.com/Aliceria/tac75modding/tree/main/docs).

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

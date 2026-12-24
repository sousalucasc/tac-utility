# Firmware e flash

## Mapa da flash (256 KB)

| Endereço | Conteúdo | Regra |
|---|---|---|
| `0x08000000–0x08004FFF` | Bootloader da RongYuan (20 KB) | **Nunca gravar** |
| `0x08004800` | Caixa de aviso: `0x55AA55AA` pede modo de atualização | Não tocar |
| `0x08005000–0x080051FF` | Cabeçalho `AT32F405 8KMKB` | Obrigatório para o boot |
| `0x08005200` | Início do aplicativo (tabela de vetores) | |
| `0x0801752C` | 7 curvas de switch, 4 KB cada (na 5.02) | |
| `0x08028000` | Configurações gerais, perfis, macros e cores | Apagado em atualização |
| `0x08032000`, `0x08032800` | Calibração: repouso e fundo por tecla | **Única do seu teclado** |
| `0x08033000` | Tipo de switch por tecla | |
| `0x08033800` + `0x1000 × perfil` | Atuação, Rapid Trigger e deadzones | |

A calibração e as configurações vêm de análise da [plataforma]. Os endereços `0x08032000`, `0x08033000` e `0x08033800` aparecem também na 5.02 deste modelo [código].

## Boot

1. A ROM do chip entra em DFU (`2E3C:DF11`) se o BOOT0 estiver alto. Ela não pode ser apagada.
2. O bootloader da RongYuan verifica a caixa de aviso e o cabeçalho.
3. Se estiver tudo certo, salta para `0x08005200`. Senão, fica em modo de atualização (`3151:502A` na plataforma).

**Atenção:** ao entrar em modo de atualização, o bootloader **apaga o aplicativo antes de receber o novo**. Não há como "só dar uma olhada".

## Firmware oficial

| Item | Valor |
|---|---|
| Versão no servidor | v502, de 07/08/2025 |
| Arquivo | [firmware-oficial/2782_v502.bin](firmware-oficial/2782_v502.bin), 133.696 bytes |
| SHA-256 | `2e188151b6025aac685855c6088959fa3d9c9058d9055bfb07a92c380b68f306` |
| 5.01, 5.03 a 5.06 | O servidor responde 404 |

O arquivo inclui bootloader, cabeçalho e aplicativo. **Não gravar inteiro em `0x08000000`.**

## Interrupções na 5.02

Só cinco têm rotina própria [código]: 3 (relógio ERTC), 16 (DMA1), 30 (TMR4), 54 (TMR6) e 77 (USB OTG_HS). Os nomes seguem a tabela do manual, conferida pela documentação da plataforma.

## Funções localizadas na 5.02

| Endereço | Função |
|---|---|
| `0x0800E5xx–0x0800E76x` | Converte a leitura do sensor em profundidade |
| `0x0800EAF8` | Decide ligar e desligar com Rapid Trigger |
| `0x0800EE0C` | Prepara os limites da tecla, inclusive deadzones |
| `0x0800F3xx` | Escolhe a curva pelo tipo de switch |
| `0x0800F6xx` | Carrega as configurações por tecla |
| `0x08012BD6` | Comando de opções gerais (`0x09`) |
| `0x080158xx` | Inicializa LEDs e SPI2 |

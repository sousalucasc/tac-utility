# Akko TAC75 HE: dossiê de hardware e firmware

Pesquisa de 24/12/2026 para o seu teclado (USB `3151:502D`, ID de modelo 2782, firmware 5.03), com switches Wooting Lekker Tikken.

## O que importa primeiro

1. **O chip é um Artery AT32F405** (Cortex-M4F, 216 MHz, 256 KB de flash), vendido com a marca RY5088. Tem manual e SVD públicos.
2. **A deadzone de baixo é descartada em apertos rápidos.** O firmware troca o seu valor por 0,10 mm fixos. Está no código da v502 e bate com as medições no seu teclado. Veja [deadzone e calibração](04-deadzone-e-calibracao.md).
3. **Já existe firmware aberto rodando nesta placa:** a libhmk, com Rapid Trigger contínuo e calibração automática. Ainda não tem RGB nem deadzone de baixo.
4. **O firmware do seu teclado (5.03) não está no servidor oficial**, que só oferece a 5.02. Sem um backup próprio, não há como voltar exatamente ao que você tem hoje.
5. **Existem dois TAC75 HE diferentes.** O seu é o da RongYuan. O outro (`38ee:0016`, BY Tech) usa outro chip e outro protocolo: nada daqui serve para ele.

## Documentos

| Arquivo | Conteúdo |
|---|---|
| [01-hardware.md](01-hardware.md) | Placa, chip, sensores, LEDs, conectores e pinos |
| [02-firmware-e-flash.md](02-firmware-e-flash.md) | Mapa da flash, boot, estrutura do firmware |
| [03-protocolo-hid.md](03-protocolo-hid.md) | Comandos USB usados pelo app |
| [04-deadzone-e-calibracao.md](04-deadzone-e-calibracao.md) | Por que a deadzone falha, curvas e calibração |
| [05-gravacao-e-recuperacao.md](05-gravacao-e-recuperacao.md) | Backup, SWD, DFU e o que nunca fazer |
| [06-caminhos.md](06-caminhos.md) | Opções para o app e o firmware, e ordem sugerida |
| [fontes.md](fontes.md) | Origem, versão e licença de cada fonte |

| Pasta | Conteúdo |
|---|---|
| `dados/` | Matriz das 83 teclas, curvas dos switches, suas medições e a configuração lida |
| `imagens/` | Fotos reais da placa e a ligação SWD |
| `datasheets/` | Datasheet, manual de referência e SVD do AT32F405 |
| `firmware-oficial/` | Firmware 5.02 do servidor do fabricante, conferido por SHA-256 |
| `ferramentas/` | Medidor de profundidade e scripts de análise usados aqui |
| `repos/` | Cópias dos projetos de referência |

## Como ler as marcações

- **[medido]**: observado no seu teclado.
- **[código]**: lido no binário 5.02 ou no driver instalado. O seu é o 5.03, então pode haver diferenças.
- **[comunidade]**: feito por outra pessoa em um TAC75 HE igual.
- **[plataforma]**: visto em teclado parecido com o mesmo chip. Confirmar antes de usar.
- **[suposição]**: ainda sem prova.

## O que falta descobrir

- A revisão impressa na **sua** placa. As fotos são de `FUN75_(5088-1049)-3M-RGB V0.1-2025_03_03`.
- O modelo exato do sensor Hall: a marcação não é legível nas fotos.
- A função dos furos 1 e 4 do conector J2 e onde fica o BOOT0.
- Se a proteção de leitura da flash está ligada no seu chip.
- A resposta magnética dos Lekker Tikken nesta placa.

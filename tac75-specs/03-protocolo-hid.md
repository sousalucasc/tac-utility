# Protocolo HID

## Transporte

- **Configuração:** interface 2, uso `FFFF:0002`, feature report de 64 bytes, report ID 0. No Windows, o buffer tem 65 bytes.
- **Eventos:** interface 1, uso `FFFF:0001`, report ID 5, 32 bytes com o ID.
- **Checksum:** byte 7 = `255 − (soma dos bytes 0 a 6)`.
- **Leitura:** enviar o comando, esperar cerca de 10 ms e ler o feature report.
- Várias marcas usam `3151:502D`. **Sempre confirmar o ID 2782** com `0x8F` antes de qualquer coisa.
- O driver da Akko aberto ao mesmo tempo pode misturar respostas. As tabelas magnéticas não repetem o comando na resposta.

## Leitura (testada no seu teclado)

| Comando | Retorno |
|---|---|
| `0x8F` | ID do modelo (bytes 1–4) e versão (bytes 7–8) |
| `0x84` | Perfil ativo |
| `0x89` | Opções gerais |
| `0xE5 sub 1 página` | Tabela por tecla |

Opções gerais, `0x89` para ler e `0x09` para gravar: byte 1 sistema, 2 camada Fn, 3 **antitoque acidental**, 4 **estabilidade do RT** (0 a 5), 5 troca WASD.
No seu teclado: `0, 1, 0, 0, 0`.

## Tabelas por tecla

| Sub | Conteúdo | Bytes por tecla |
|---|---|---:|
| `00` | Atuação | 2 |
| `01` | Soltura | 2 |
| `02`, `03` | Rapid Trigger: apertar, soltar | 2 |
| `04` | Ponto do DKS | 2 |
| `05` | Tempo do Mod-Tap (×10 ms) | 1 |
| `06` | Deadzone de baixo | 2 |
| `07` | Modo; `0x80` = Rapid Trigger ligado | 1 |
| `08` / `0A` | Ações do DKS: gravar / ler | 4 |
| `09` | Par do Snap Tap | 1 |
| `FB` | **Deadzone de cima** | **1** |
| `FC` | Tipo de switch | 1 |
| `FE` | Progresso da calibração | 2 |
| `FF` | Valor de sensor por tecla | 2 |

- Valores em **1/200 mm** no firmware 5.xx.
- A deadzone de cima tem **1 byte** por tecla neste modelo. Alguns projetos documentam 2 bytes e por isso leem valores sem sentido. O driver oficial e o [código] da 5.02 confirmam 1 byte.

## Gravação (testada no seu teclado, na tecla Insert)

`0x65, sub, 0, tecla, último, 0, 0, checksum, dados...` grava uma tecla. `último = 1` manda salvar; antes dele, desligar o teclado descarta tudo [código].

- Depois do pacote que salva, o teclado fica cerca de 200 ms ocupado e **responde zeros**.
- O fim é avisado pelo evento `05 0F 00`.
- Sem reenvio, 11 de 12 testes de gravar e voltar passaram. Em um, algum valor não pegou, e a causa não foi encontrada. Com reenvio do que faltou, 6 de 6.
- As tabelas são lidas da memória de trabalho: a releitura não prova que o valor sobrevive a desligar o teclado.

## Profundidade ao vivo (testada)

- Ligar: `1B 01`. Desligar: `1B 00`. Não altera a configuração.
- Evento: `05 1B lo hi tecla`, em 1/200 mm.
- Chega em passos de cerca de **0,10 mm**, pelo motivo explicado em [deadzone e calibração](04-deadzone-e-calibracao.md).

## Mapas de teclas e perfis

Da 5.02 deste modelo [código]; leitura, gravação e troca de perfil conferidas no 5.03 [medido].

| Comando | Efeito |
|---|---|
| `8A perfil FF página camada` | Lê o mapa principal: 8 páginas de 16 teclas, 4 bytes por tecla |
| `90 sistema camada FF página` | Lê a camada Fn. Sistema 0 é Windows |
| `0A perfil tecla 0 0 salvar camada` + 4 bytes na posição 8 | Grava uma tecla do mapa principal |
| `10 sistema camada tecla` + 4 bytes na posição 8 | Grava uma tecla da camada Fn e já salva |
| `04 perfil` | Ativa o perfil, de 0 a 3. As leituras só valem uns 60 ms depois |

- **Só grave o mapa do perfil ativo.** O firmware altera a cópia do perfil ativo na memória e salva ela inteira no perfil pedido: gravar em outro perfil copia um por cima do outro.
- A camada Fn é uma só para os quatro perfis. O byte 2 da resposta de `89` diz qual das duas está em uso.
- Os mapas originais do teclado estão em [dados/mapas-lidos-2026-12-24.json](dados/mapas-lidos-2026-12-24.json).

## Calibração

Da 5.02 deste modelo [código]. Usada nas 83 teclas pelo app em 24/12/2026.

1. `1C 01`, cerca de 2 s sem encostar, `1C 00`: salva o repouso médio de todas as teclas.
2. `1E 01`, apertar as teclas, `1E 00`: salva o fundo de quem andou mais de 500 unidades do sensor. As outras mantêm o fundo antigo.

- **Entre o liga e o desliga, o teclado não digita.** O app precisa sempre mandar o desliga.
- Dá para copiar a calibração ([como](05-gravacao-e-recuperacao.md)), mas não há comando para devolvê-la.
- Durante o passo 2, a profundidade é relativa ao ponto mais fundo já visto. Um aperto pela metade também aparece como curso completo.

## Comandos perigosos

| Comando | Efeito |
|---|---|
| `7F 55 AA 55 AA` | Entra em atualização e **apaga o aplicativo e as configurações** |
| `AC` | Apaga memória flash |
| `01` | Restaura os padrões |
| `1C`, `1E` | Iniciam a calibração |

O app deve ter uma lista de comandos permitidos e nunca aceitar bytes livres.

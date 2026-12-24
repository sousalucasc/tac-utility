# Caminhos

| | App com firmware original | Correção no firmware da Akko | Firmware aberto (libhmk) |
|---|---|---|---|
| Sem Electron | Sim | Sim | Sim |
| Deadzone confiável | Não, só o contorno | Sim, se a correção funcionar | Sim, depois de programar |
| Calibração para 4 mm | Limitada | Possível, trocando a curva | Sim, com curva própria |
| Rapid Trigger contínuo | Não verificado | Não | Já existe |
| RGB e atalhos Fn | Mantém | Mantém | **Precisa ser feito** |
| Abrir o teclado | Não | Só para o backup, mas é essencial | Sim |
| Risco | Baixo | Alto | Médio a alto |
| Ponto fraco | O firmware continua decidindo | Base 5.02, e o seu é 5.03 | Muito a construir |

## Recomendação

**App próprio em Rust com GPUI, e firmware baseado na libhmk.** É o único caminho que entrega deadzone e calibração de verdade para os Lekker Tikken. O app pode nascer falando com o firmware original e ganhar suporte ao novo depois.

A libhmk é **GPL-3.0**: se você distribuir o firmware modificado, precisa publicar o código dele.

## Ordem sugerida

1. **App, só leitura:** identificar o teclado, mostrar o layout, a configuração e a profundidade ao vivo.
2. **App, edição:** gravar atuação, Rapid Trigger e deadzones, com cópia antes e releitura depois. Avisar quando a deadzone não terá efeito.
3. **Preparar o hardware:** foto da sua placa, ST-Link e backup duplo.
4. **Firmware base:** compilar a libhmk do TAC75 e conferir com o binário publicado, sem gravar.
5. **Medir os Lekker Tikken:** registrar repouso, fundo e curva reais.
6. **Firmware próprio:** deadzones, curva de 4 mm, Fn e RGB.
7. **Gravar**, só com backup conferido.

As etapas 1 e 2 não dependem de abrir o teclado.

## Cuidados para a libhmk nesta placa

- Usar `ADC_MUX_ONE_HOT`: a seleção de linhas é uma por vez.
- Manter `invert_adc`: a leitura cai ao apertar.
- Limitar o aplicativo a `0x08005200–0x080257FF`.
- As configurações dela ocupam os últimos 32 KB, a partir de `0x08038000`.
- O mapa de teclas começa vazio, e 7 posições sem tecla leem como apertadas.
- Um backup das áreas `0x08032000` a `0x080377FF` preserva a calibração original.

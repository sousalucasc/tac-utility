# Deadzone e calibração

## Resultado

**Em apertos rápidos, o firmware ignora a deadzone de baixo que você configurou e usa 0,10 mm.** Como apertar rápido é o normal em jogo, na prática a opção não faz nada.

## Como o firmware decide [código, 5.02]

```text
limite = curso máximo da curva − deadzone de baixo

se profundidade ≥ limite: a tecla fica ligada
senão:                    vale o Rapid Trigger
```

Isso estaria certo. O problema é uma troca feita antes:

```text
se a tecla foi de 0,10 mm a 2,80 mm em até 100 ciclos:
    limite  = curso máximo − MARGEM
    atuação = pelo menos 0,30 mm
    Rapid Trigger = pelo menos MARGEM

MARGEM = 0,10 mm + 0,05 mm × estabilidade do RT
```

A opção **antitoque acidental** força essa mesma troca o tempo todo. No seu teclado ela está desligada e a estabilidade está em 0, então a margem é 0,10 mm. A duração de um ciclo não foi determinada.

## Conferência no seu teclado [medido]

Tecla D: deadzone de 0,30 mm, Rapid Trigger soltando em 0,20 mm, fundo em 3,50 mm.

| Aperto | Tempo até 2,8 mm | Limite previsto | Soltura prevista | Soltura medida |
|---|---:|---:|---:|---:|
| Rápido, 4 vezes | 4 a 12 ms | 3,40 mm | 3,30 mm | **3,30 mm** nas 4 |
| Lento, 1 vez | 1788 ms | 3,20 mm | 3,10 mm | **3,10 mm** |

A previsão considera os passos de 0,10 mm. Em outro aperto, de 36 ms e fundo em 3,425 mm, a tecla soltou em 3,225 mm. Com a deadzone ativa ela ainda estaria presa, então 36 ms também conta como rápido.

**Limites da prova:** o código é da 5.02 e o seu é 5.03; e houve só um aperto lento até o fundo. As duas evidências concordam, mas são de fontes diferentes.

Dados: [rodada 1](dados/medicao-1-tecla-D.csv) e [rodada 2](dados/medicao-2-teclas-D-e-B.csv). Colunas: tempo em ms, evento, profundidade em 1/200 mm, fase.

## Resolução real

A profundidade só é atualizada quando muda **mais que a margem**. Com estabilidade 0, isso dá passos de cerca de 0,10 mm, que é o que medimos. O "0,005 mm" é a unidade do ajuste, não a precisão da leitura filtrada.

## Conversão para milímetros [código]

```text
posição = (repouso − leitura) × 2048 ÷ (repouso − fundo)
profundidade = curva[tipo de switch][posição]
```

- Repouso e fundo vêm da calibração de cada tecla.
- A curva é fixa, por tipo de switch.
- No fundo calibrado, o resultado é sempre o máximo da curva.

| Curva | Tipos que a usam | Máximo |
|---:|---|---:|
| 0 | 0 (Gateron, o seu) e os não reconhecidos | 3,50 mm |
| 1 a 6 | Outros tipos listados pela Akko | 3,45 a 3,55 mm |

**Nenhuma curva chega a 4,0 mm.** Para os Lekker Tikken, os milímetros mostrados são nominais: o curso inteiro é comprimido em 3,50 mm e a forma da curva pode não ser a do seu ímã. Trocar o tipo de switch no driver não cria um perfil de 4 mm. As curvas estão em [dados/curvas-switch-v502.csv](dados/curvas-switch-v502.csv).

A sua B parou em 3,30 a 3,46 mm. Isso indica que ela não alcançou o fundo gravado na calibração. Recalibrar pode ajudar.

## Contorno possível, sem trocar o firmware (não testado)

Pelo código, **estabilidade do RT = 4** deixa a margem em 0,30 mm, inclusive nos apertos rápidos. No driver isso deve aparecer como 100 ms.

O custo é alto, porque vale para o teclado todo:
- O Rapid Trigger passa a ter mínimo de 0,30 mm nos apertos rápidos.
- A profundidade passa a atualizar em passos de 0,30 mm.

## O que um firmware próprio deve fazer

- Aplicar as deadzones **sempre**, sem depender da velocidade.
- Aprender repouso e fundo por tecla e guardar os dois.
- Usar uma curva medida para o Lekker Tikken, com 4,0 mm.
- Separar o filtro de ruído da sensibilidade do Rapid Trigger.

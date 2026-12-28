**Firmware 2.0: faster keys, and no more repeated taps.** Update the firmware too: these changes are in the keyboard, not only in the app. · [Português abaixo](#português)

## Download

- **`TEC-0.7.0-windows-x64.zip`**: the app. Extract it and open `tec.exe`, no installation needed. The firmware is included.
- `tac75he-firmware-2.0.bin`: just the firmware image. To flash it, use the app.

Windows may show a SmartScreen warning because the executable is not signed.

## What's new

### Fixed: one tap could count as several
Without Rapid Trigger, a key was pressed and released at exactly the same point. A finger trembling right there turned one tap into several. Now the key only releases 0.1 mm above the actuation point. The actuation point itself did not move.

### Keys follow your finger more closely
The firmware now smooths the sensors less when your finger is fast, on every key. The row with your Rapid Trigger or Direct Trigger keys is also read more often. How far the reading lags behind the finger, measured on one real keyboard:

| | Before | Firmware 2.0 |
|---|:---:|:---:|
| Row with Rapid Trigger or Direct Trigger keys | 3.9 ms | **0.6 ms** |
| Other row measured | 3.9 ms | **0.9 ms** |

There is nothing to turn on.

### Auto calibration
The keyboard can learn where each key bottoms out from your full presses. Useful after changing a switch or adding a spacer. It is **off by default**: turn it on under **Settings > Calibration**. The guided calibration is still there.

### Also
- The demo keyboard now starts with a 0.15 mm bottom deadzone, like the real one.

## Updating

Already on the custom firmware? Update under **Settings > Firmware**. Settings, profiles and calibration are kept.

## ⚠️ Before replacing the Akko firmware

You do not need the custom firmware to use the app. If you want to install it:

- **It has been tested on a single keyboard.** The checks before flashing lower the risk, but do not remove it.
- **Akko's firmware is erased** and cannot be backed up first.
- **All four profiles are erased.** The app only restores the active one: export the others first.
- **Going back to the official 5.02 has never been tested on a real keyboard**, only on a simulated one running the original bootloader.
- It only works on the board with USB `3151:502D`. The other TAC75 HE board, `38EE:0016`, is not supported.
- If something goes very wrong, recovery may require opening the keyboard.

Read [all the risks](https://github.com/sousalucasc/tac-utility#risks). Use it at your own risk.

---

## Português

**Firmware 2.0: teclas mais rápidas, e sem toque repetido.** Atualize também o firmware: as mudanças ficam no teclado, e não só no app.

- **Corrigido: um toque podia contar como vários.** Sem Rapid Trigger, a tecla acionava e soltava no mesmo ponto exato, e um dedo tremendo ali repetia o toque. Agora ela só solta 0,1 mm acima do ponto de atuação, que continua no mesmo lugar.
- **As teclas acompanham o dedo mais de perto.** O firmware suaviza menos os sensores quando o dedo é rápido, em todas as teclas, e lê mais vezes a linha com teclas em Rapid Trigger ou Direct Trigger. O atraso da leitura, medido em um teclado de verdade, caiu de 3,9 ms para **0,6 ms** nessa linha e **0,9 ms** na outra linha medida. Não há nada para ligar.
- **Auto calibração.** O teclado aprende o fundo de cada tecla com os seus apertos completos, o que ajuda ao trocar switch ou espaçador. Vem **desligada**: ligue em **Ajustes > Calibração**. A calibração guiada continua.
- **Já usa o firmware próprio?** Atualize em **Ajustes > Firmware**. Ajustes, perfis e calibração continuam.

**Antes de trocar o firmware da Akko**, leia [todos os riscos](https://github.com/sousalucasc/tac-utility/blob/main/README.pt-BR.md#riscos). O próprio foi testado em um teclado só, e só serve na placa de USB `3151:502D`. A volta à 5.02 só foi testada em um teclado simulado. No pior caso, a recuperação exige abrir o teclado. Use por sua conta e risco.

---

The firmware is GPL-3.0, based on [libhmk](https://github.com/peppapighs/libhmk) and the [TAC75 port](https://github.com/Aliceria/libhmk-for-tac75). Its source is in [`firmware/`](https://github.com/sousalucasc/tac-utility/tree/v0.7.0/firmware). Akko's firmware belongs to Akko and is not included. Independent project, not affiliated with Akko or Wooting.

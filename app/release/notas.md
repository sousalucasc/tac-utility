**Firmware 2.20: Snap Tap, typing mode, and 0.05 mm.** Update the firmware too: these changes are in the keyboard, not only in the app. · [Português abaixo](#português)

## Download

- **`TEC-0.8.0-windows-x64.zip`**: the app. Extract it and open `tec.exe`, no installation needed. The firmware is included.
- `tac75he-firmware-2.20.bin`: just the firmware image. To flash it, use the app.

Windows may show a SmartScreen warning because the executable is not signed.

## What's new

### Snap Tap (SOCD)
Link two opposite keys, like A and D. With both held, the keyboard sends only one, so you can change direction without releasing the first. You choose the keys and the rule on the **Advanced keys** screen: the last key pressed, the deepest one, always the same one, or neither. Pairs belong to a profile and start empty.

**Official CS2 servers kick players for it, and the osu! rules do not allow it.** Check the rules of each game.

### Typing mode
<kbd>Fn</kbd>+<kbd>R-Ctrl</kbd> turns off Rapid Trigger and Snap Tap on every key, for when you leave the game to write something. Press it again and the profile works as before. The Scroll Lock LED now shows this mode, and no longer Scroll Lock itself.

### Down to 0.05 mm
Actuation and Rapid Trigger now go down to 0.05 mm. In about 2,800 recorded presses, it added no false press over 0.10 mm. Near the top of the travel, sensor noise still sets the limit, at about 0.1 mm for Rapid Trigger and 0.2 mm for actuation.

### Removed: Direct Trigger
Since firmware 2.0, every key uses the light filter that was its main advantage. Keys that used it become Rapid Trigger, with the same values.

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

**Firmware 2.20: Snap Tap, modo digitação e 0,05 mm.** Atualize também o firmware: as mudanças ficam no teclado, e não só no app.

- **Snap Tap (SOCD).** Junta duas teclas opostas, como A e D: com as duas apertadas, o teclado envia só uma. Você escolhe as teclas e a regra na tela **Teclas Avançadas**: a última apertada, a mais funda, sempre a mesma, ou nenhuma. Os pares são de cada perfil, que começa sem nenhum. **Os servidores oficiais do CS2 expulsam quem usa, e as regras do osu! não permitem.** Veja a regra de cada jogo.
- **Modo digitação.** <kbd>Fn</kbd>+<kbd>R-Ctrl</kbd> desliga o Rapid Trigger e o Snap Tap em todas as teclas, para quando você sai do jogo e vai escrever. Aperte de novo e o perfil volta como estava. O LED do Scroll Lock agora mostra esse modo, e não mais o Scroll Lock.
- **Até 0,05 mm.** A atuação e o Rapid Trigger vão até 0,05 mm. Em cerca de 2.800 toques gravados, isso não criou nenhum toque falso a mais que 0,10 mm. No começo do curso, o ruído do sensor ainda é o limite: cerca de 0,1 mm no Rapid Trigger e 0,2 mm na atuação.
- **Saiu o Direct Trigger.** Desde o firmware 2.0, todas as teclas usam o filtro leve que era a vantagem dele. As teclas que o usavam viram Rapid Trigger, com os mesmos valores.
- **Já usa o firmware próprio?** Atualize em **Ajustes > Firmware**. Ajustes, perfis e calibração continuam.

**Antes de trocar o firmware da Akko**, leia [todos os riscos](https://github.com/sousalucasc/tac-utility/blob/main/README.pt-BR.md#riscos). O próprio foi testado em um teclado só, e só serve na placa de USB `3151:502D`. A volta à 5.02 só foi testada em um teclado simulado. No pior caso, a recuperação exige abrir o teclado. Use por sua conta e risco.

---

The firmware is GPL-3.0, based on [libhmk](https://github.com/peppapighs/libhmk) and the [TAC75 port](https://github.com/Aliceria/libhmk-for-tac75). Its source is in [`firmware/`](https://github.com/sousalucasc/tac-utility/tree/v0.8.0/firmware). Akko's firmware belongs to Akko and is not included. Independent project, not affiliated with Akko or Wooting.

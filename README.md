# TAC75 Config

**English** · [Português](README.pt-BR.md)

An app to configure the **Akko TAC75 HE** on Windows, written in Rust with no Electron, plus an **optional custom firmware**.

**[Download the latest version](https://github.com/sousalucasc/tac75-config/releases/latest)** · 64-bit Windows 10 or 11, no installation

![Quick settings, with live key depth](imagens/rapidas.png)

> [!CAUTION]
> **Installing the custom firmware can brick your keyboard.** It erases Akko's firmware, it has been tested on **a single keyboard**, and in the worst case recovery means opening the keyboard and using an SWD programmer. Read [Risks](#risks) first.
>
> The app also works with the original Akko firmware. If you only want to change settings, **you do not need to install any firmware**.

## Features

| | Akko firmware | Custom firmware |
|---|:---:|:---:|
| Per-key actuation point and Rapid Trigger | ✅ | ✅ |
| Top deadzone | ✅ | ✅ |
| Bottom deadzone | Slow presses only | At any speed |
| Four profiles, with export and import | ✅ | ✅ |
| Remapping, including the Fn layer | ✅ | ✅ |
| Live key depth | ✅ | ✅ |
| Guided calibration | ✅ | One press per key |
| A different switch per key, with spacers | ❌ | ✅ (since 1.04) |
| Lighting (RGB) | Still works, but the app cannot configure it | ❌ |
| Windows key lock, WASD/arrows swap, mouse wheel | ✅ | ❌ |

The app opens in English. To use it in Portuguese, go to **Settings > General settings**.

<a name="riscos"></a>
## Risks

### What is safe

- **Opening the app and looking around** writes nothing. With no keyboard connected, it opens in demo mode.
- **Changing settings, profiles and keys** can be undone. Before the first write of each connection, the app saves a backup to `Documents\TAC75 Config\copias`. After writing, it reads everything back and, if something does not match, restores the previous values.

### ⚠️ Calibrating with the Akko firmware

**This cannot be undone.** The old calibration is replaced, and the keyboard does not accept the old one back. If the result is bad, the only way out is to calibrate again.

### 🛑 Installing the custom firmware

| Risk | What it means |
|---|---|
| **Akko's firmware is erased** | This happens before the new one is sent, and the original cannot be backed up first |
| **There is no way back to 5.03** | Akko does not publish it. The only possible way back is to the official 5.02 |
| **Going back to 5.02 has not been tested by this project on a real keyboard** | Only on a simulated one. You also need to find the 5.02 file yourself: it belongs to Akko and is not included here |
| **It has been tested on a single keyboard** | A TAC75 HE that was running 5.03. Another board revision may have its sensors in different places |
| **It may require opening the keyboard** | A safety guard returns the keyboard to update mode if the firmware fails. It does not cover a fault that happens before the guard runs, right at power-on. In that case, only an SWD programmer helps |
| **All four profiles are erased** | The app backs up and can restore **only the active profile**. Export the other three first, under My profiles |
| **Your warranty may not cover it** | This is unofficial firmware |
| **Akko's software stops working** | The custom firmware only talks to this app |

**Do not install it if:**

- your keyboard is not an **Akko TAC75 HE** with USB `3151:502D` and ID `2782`, even if it looks similar;
- it is your only keyboard;
- you cannot accept the chance of losing it.

**Before installing:**

1. Export all four profiles, under My profiles.
2. Close Akko Cloud Driver, including in the Windows tray.
3. Leave only one TAC75 HE connected, plugged directly into the PC by cable.
4. Keep another keyboard at hand. This one stops typing while it is being flashed.
5. Use a PC that will not shut down or go to sleep halfway through.

**While flashing, do not unplug the cable and do not close the app.**

**What the app does to reduce the risk:** it checks the position of the sensors before erasing, backs up the active profile, sends the firmware in blocks verified by the keyboard itself, and only approves the new firmware if the sensors match. This lowers the risk but does not remove it.

### If something goes wrong

| What happened | What to do |
|---|---|
| Flashing stopped halfway | The keyboard stays in update mode and does not type. Open the app and flash again |
| It was flashed, but the keyboard does not respond | Unplug the cable and plug it back in, up to 4 times. It should return to update mode on its own |
| It does not show up in any mode | Only by opening the keyboard, with SWD. See [flashing and recovery](tac75-specs/05-gravacao-e-recuperacao.md) (in Portuguese) |

**Never** write to the bootloader region (`0x08000000` to `0x08004FFF`) or erase the whole chip. Without the bootloader, there is no recovery over USB.

### During use

- **One program at a time.** Another program talking to the keyboard at the same time can mix up the replies and show wrong values.
- **The millimeters are estimates.** The switch curves were not measured with instruments, and for 11 models even the travel is assumed.
- **Changed a switch or a spacer?** Calibrate those keys again. Until then, their depth will be wrong.
- **Very shallow actuation:** on the custom firmware, below about 0.2 mm (0.4 mm up to version 1.04) the key registers around that point because of the noise filter. At those values, a light touch already counts as a press.
- **The executable is not signed.** Windows may show a SmartScreen warning. Only download it from the [releases page](https://github.com/sousalucasc/tac75-config/releases) and check the SHA-256.

**Use it at your own risk.** The project is provided as is, with no warranty of any kind.

## Screens

**Switch selector**, with a different one per key:

![Switch selector](imagens/switches.png)

| Remap | Warning before flashing the firmware |
|---|---|
| ![Remap](imagens/remapear.png) | ![Warning before flashing](imagens/firmware.png) |

## Building

You need stable Rust and Visual Studio Build Tools, with C++ and the Windows SDK.

```powershell
cd app
cargo run --release -p tac75
```

## Folders

The documentation inside these folders is in Portuguese.

| Folder | Contents |
|---|---|
| [`app/`](app/README.md) | The app, in Rust and GPUI |
| [`firmware/`](firmware/README.md) | The custom firmware, its tests and how to build it |
| [`tac75-specs/`](tac75-specs/) | What is known about the hardware and the protocol |

## Licenses and credits

- **Firmware:** GPL-3.0, based on [libhmk](https://github.com/peppapighs/libhmk) and the [TAC75 port](https://github.com/Aliceria/libhmk-for-tac75).
- **Nunito Sans font:** SIL Open Font License.
- **App:** no license chosen yet.

Independent project, not affiliated with Akko or Wooting.

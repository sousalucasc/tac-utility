<div align="center">

<img src="app/assets/icon/icon.svg" width="92" alt="">

# TEC

**TAC Enhanced Control**

A fast, native configurator for the **Akko TAC75 HE**, with an optional custom firmware.<br>
Written in Rust. No Electron.

[![Release](https://img.shields.io/github/v/release/sousalucasc/tac-utility?style=flat-square&label=release&labelColor=181A1B&color=FFD45C)](https://github.com/sousalucasc/tac-utility/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-3B82F6?style=flat-square&labelColor=181A1B)
![Rust and GPUI](https://img.shields.io/badge/Rust-GPUI-63B79F?style=flat-square&labelColor=181A1B)
![Firmware under GPL-3.0](https://img.shields.io/badge/firmware-GPL--3.0-7C848D?style=flat-square&labelColor=181A1B)

**[Download](https://github.com/sousalucasc/tac-utility/releases/latest)** ·
[Features](#features) ·
[Get started](#get-started) ·
[Risks](#risks) ·
[Português](README.pt-BR.md)

<img src="imagens/demo.gif" width="900" alt="Selecting two keys, watching them move live, and turning on Continuous Rapid Trigger">

</div>

> [!CAUTION]
> **The custom firmware can brick your keyboard.** It erases Akko's firmware and has been tested on **a single keyboard**. In the worst case, recovery means opening the keyboard and using an SWD programmer. Read the [risks](#risks) first.
>
> **You do not need it to use the app.** TEC also works with the original Akko firmware.

## Features

<table>
<tr>
<td width="50%" valign="top">

### Per-key control
Actuation point, Rapid Trigger and deadzones for each key. The visualizer shows the actuation point, both deadzones and the key moving, live.

</td>
<td width="50%" valign="top">

### Changes you can undo
<kbd>Ctrl</kbd>+<kbd>Z</kbd> works on everything you edit. TEC backs up your settings before the first write and checks the keyboard after each one.

</td>
</tr>
<tr>
<td valign="top">

### Mixed switches
Choose the switch in each key from a list of 54, and enter spacers in 0.05 mm steps. *Custom firmware.*

</td>
<td valign="top">

### Four profiles
Switch them on the keyboard with a shortcut. Export and import them as files, and remap both layers, including Fn.

</td>
</tr>
<tr>
<td valign="top">

### Lighting
One color for every key, with brightness. The keyboard follows as you drag, and <kbd>Fn</kbd>+<kbd>L</kbd> turns it on and off. *Custom firmware.*

</td>
<td valign="top">

### Windows key lock
<kbd>Fn</kbd>+<kbd>Win</kbd> locks the Windows key while you play. The white LEDs show Caps Lock, typing mode and the lock. *Custom firmware.*

</td>
</tr>
</table>

<p align="center"><img src="imagens/rgb.png" width="820" alt="RGB settings screen, with every key lit in purple"></p>

| Switch selector | Remap |
|:---:|:---:|
| <img src="imagens/switches.png" alt="Switch selector, with a different switch per key"> | <img src="imagens/remapear.png" alt="Remap screen"> |

### Akko firmware or custom firmware?

| | Akko | Custom |
|---|:---:|:---:|
| Per-key actuation point and Rapid Trigger | ✅ | ✅ |
| Top deadzone | ✅ | ✅ |
| Four profiles, export and import | ✅ | ✅ |
| Remapping, with the Fn layer | ✅ | ✅ |
| Live key depth | ✅ | ✅ |
| Guided calibration | ✅ | One press per key |
| Auto calibration, learned as you type | ❌ | ✅ |
| Reading that follows a fast finger | – | ✅ |
| Bottom deadzone | Slow presses only | **At any speed** |
| Continuous Rapid Trigger | ❌ | ✅ |
| A different switch per key, with spacers | ❌ | ✅ |
| Snap Tap (SOCD) | Exists, but TEC cannot configure it | ✅ |
| Typing mode | ❌ | ✅ |
| Lighting (RGB) | Works, but TEC cannot configure it | One color and brightness, no effects. Fn + L turns it on and off |
| Windows key lock | ✅ | ✅ |
| WASD/arrows swap, mouse wheel | ✅ | ❌ |

<div align="center">
<img src="imagens/rapid.png" width="820" alt="Rapid Trigger screen, with Continuous RT turned on for B, N and M">
</div>

## Speed

Firmware 2.0 smooths the sensors less when your finger is fast, and reads the row with your Rapid Trigger keys more often. How far the reading lags behind the finger, measured on one real keyboard:

| | Before | Firmware 2.0 |
|---|:---:|:---:|
| Row with Rapid Trigger keys | 3.9 ms | **0.6 ms** |
| Other row measured | 3.9 ms | **0.9 ms** |

There is nothing to turn on: the keyboard picks the row by itself.

Since firmware 2.20, actuation and Rapid Trigger go down to 0.05 mm. In about 2,800 recorded presses, 0.05 mm added no false press over 0.10 mm. Near the top of the travel, sensor noise still sets the limit, at about 0.1 mm.

## Snap Tap (SOCD)

Links two opposite keys, like A and D. With both held, the keyboard sends only one of them, so you can change direction without releasing the first key. Needs firmware 2.20.

On the **Advanced keys** screen, click two keys, or use the button that adds A + D and W + S. Each pair has its own rule: the last key pressed, the deepest one, always the same one, or neither. Pairs belong to a profile and start empty.

<div align="center">
<img src="imagens/pares.png" width="820" alt="Advanced keys screen, with the A + D, W + S and arrow pairs">
</div>

> [!WARNING]
> Official CS2 servers kick players for it, and the osu! rules do not allow it. Check the rules of each game, and keep the pairs in a profile of their own.

## Typing mode

<kbd>Fn</kbd>+<kbd>R-Ctrl</kbd> turns off Rapid Trigger and Snap Tap on every key, for when you leave the game to write something. The Scroll Lock LED stays on meanwhile. Press it again and the profile works as before: nothing in it is changed. Keys that use Rapid Trigger register at 1.6 mm or deeper in this mode, so a resting finger does not type. The keyboard always starts with it off. Needs firmware 2.20.

## Get started

1. Download `TEC-…-windows-x64.zip` from the **[latest release](https://github.com/sousalucasc/tac-utility/releases/latest)** and extract it.
2. Close Akko Cloud Driver, including in the Windows tray.
3. Open `tec.exe`. There is nothing to install.

With no keyboard connected, TEC opens in demo mode, so you can look around first. It starts in English; Portuguese is under **Settings > General settings**.

<details>
<summary><b>Installing the custom firmware</b> (optional)</summary>

<br>

**Read the [risks](#risks) before you start.** Then:

1. Export all four profiles, under **My profiles**. The app only restores the active one.
2. Leave only one TAC75 HE connected, by cable, directly to the PC.
3. Keep another keyboard or the mouse at hand. This keyboard stops typing while it is being flashed.
4. Make sure the PC will not shut down or go to sleep.
5. Go to **Settings > Firmware** and follow the steps. **Do not unplug the cable or close the app.**
6. When it finishes, restore your settings from the backup and run the guided calibration.

Already on the custom firmware? Updating keeps your settings, profiles and calibration.

<div align="center">
<img src="imagens/firmware.png" width="760" alt="Warning shown before flashing the firmware">
</div>

</details>

<a name="riscos"></a>
## Risks

### Using the app

| | |
|---|---|
| 🟢 **Looking around** | Writes nothing |
| 🟢 **Changing settings, profiles and keys** | Can be undone. A backup goes to `Documents\TEC\copias`, and if a write does not match, the previous values come back |
| 🟡 **Calibrating with the Akko firmware** | **Cannot be undone.** The old calibration is replaced. If the result is bad, calibrate again |
| 🔴 **Installing the custom firmware** | Can brick the keyboard. See below |

### Installing the custom firmware

| Risk | What it means |
|---|---|
| **Akko's firmware is erased** | This happens before the new one is sent, and the original cannot be backed up first |
| **There is no way back to 5.03** | Akko does not publish it. The only way back is the official 5.02 |
| **Going back to 5.02 was never tested on a real keyboard** | Only on a simulated one, running the original bootloader. TEC downloads the 5.02 from Akko's server and keeps it on your PC before erasing anything |
| **It was tested on a single keyboard** | A TAC75 HE that was on 5.03. TEC refuses any board or Akko version it does not recognize, but it cannot see everything |
| **You may have to open the keyboard** | A guard returns it to update mode if the firmware fails, but it cannot cover a fault that happens before the guard runs. Then only an SWD programmer helps |
| **All four profiles are erased** | The app backs up and restores **only the active one** |
| **Your warranty may not cover it** | This is unofficial firmware |
| **Akko's software stops working** | The custom firmware only talks to TEC |

> [!WARNING]
> **Do not install it if** your keyboard is not an **Akko TAC75 HE** with USB `3151:502D` and ID `2782`, even if it looks the same; if it is your only keyboard; or if you cannot accept losing it.

> [!IMPORTANT]
> **The TAC75 HE is sold with two different boards that look the same.** The custom firmware is only for the one with USB `3151:502D`. TEC tells them apart by itself. Without plugging it in, the serial number on the label under the keyboard gives a hint: Akko's download page reportedly assigns this board to serials whose last five digits are **32000 or less**.

**What TEC does to lower the risk:** before erasing Akko's firmware, it checks the USB ID, the model ID, the Akko version (5.02 or 5.03) and the position of all 83 keys, and refuses if anything is different. It also saves Akko's 5.02 on your PC, backs up the active profile, sends the firmware in blocks that the keyboard verifies, and only approves it if the sensors match. The confirm button stays locked for five seconds, so you can read the warning. This lowers the risk. It does not remove it.

### If something goes wrong

| What happened | What to do |
|---|---|
| Flashing stopped halfway | The keyboard stays in update mode and does not type. Open TEC and flash again |
| It was flashed, but does not respond | Unplug the cable and plug it back in, up to 4 times. It should return to update mode on its own |
| It does not show up in any mode | Only by opening the keyboard, with SWD. See [flashing and recovery](tac75-specs/05-gravacao-e-recuperacao.md) (in Portuguese) |

**Never** write to the bootloader (`0x08000000` to `0x08004FFF`) or erase the whole chip. Without the bootloader, there is no recovery over USB.

## Good to know

- **One program at a time.** Another program talking to the keyboard can mix up the replies.
- **Millimeters are estimates.** The switch curves were not measured with instruments, and for 11 models even the travel is assumed.
- **Changed a switch or a spacer?** Calibrate those keys again, or turn on **Auto calibration** under **Settings > Calibration** and keep typing: it may take about 40 full presses per key. Until then, their depth is wrong.
- **Very shallow actuation:** on the custom firmware, anything below about 0.2 mm registers around that point because of the noise filter. At those values, a light touch counts as a press.
- **SmartScreen:** the executable is not signed, so Windows may warn you. Only download it from the [releases page](https://github.com/sousalucasc/tac-utility/releases) and check the SHA-256.
- **Coming from TAC75 Config?** It is the same app with a new name. TEC moves your profiles and backups to its own folder the first time it opens.

## Build it yourself

You need stable Rust and Visual Studio Build Tools, with C++ and the Windows SDK.

```powershell
cd app
cargo run --release -p tac75
```

| Folder | Contents |
|---|---|
| [`app/`](app/README.md) | The app, in Rust and GPUI |
| [`firmware/`](firmware/README.md) | The custom firmware, a virtual TAC75 that runs its tests, and how to build it |
| [`tac75-specs/`](tac75-specs/) | What is known about the hardware and the USB protocol |

The documentation inside these folders is in Portuguese.

## License and credits

- **Firmware:** GPL-3.0, based on [libhmk](https://github.com/peppapighs/libhmk) and on the [TAC75 port](https://github.com/Aliceria/libhmk-for-tac75).
- **Font:** Nunito Sans, under the SIL Open Font License.
- **App:** no license chosen yet.

<div align="center">
<br>
<sub>Independent project, not affiliated with Akko or Wooting. Provided as is, with no warranty. <b>Use it at your own risk.</b></sub>
</div>

TEC (TAC Enhanced Control) 0.8.0, with custom firmware 2.20

For the Akko TAC75 HE (USB 3151:502D, ID 2782), on 64-bit Windows 10 or 11.
Open tec.exe. No installation needed.

The app works with the original Akko firmware. Installing the custom firmware is
optional, under Settings > Firmware.

COMING FROM TAC75 CONFIG?
It is the same app with a new name. Close the old one first. TEC moves your
profiles and backups from Documents\TAC75 Config to Documents\TEC.

NEW IN THIS VERSION
- Snap Tap (SOCD), under Advanced keys. Not allowed in osu! or on official CS2
  servers: check the rules of each game.
- Typing mode: Fn + R-Ctrl turns off Rapid Trigger and Snap Tap until you press it
  again. The Scroll Lock LED shows it.
- Actuation and Rapid Trigger down to 0.05 mm.
- Direct Trigger is gone. Keys that used it become Rapid Trigger.
Update the firmware too: these are in the keyboard, not in the app.

ALREADY USING THE CUSTOM FIRMWARE?
Update under Settings > Firmware. Settings, profiles and calibration are kept.

BEFORE REPLACING THE AKKO FIRMWARE
- The TAC75 HE is sold with two boards that look the same. The custom firmware is
  only for the one with USB 3151:502D. The app checks the model, the Akko version
  and all 83 keys before erasing anything, and refuses if something is different.
- The custom one has been tested on ONE keyboard only.
- Akko's firmware is erased and cannot be backed up first.
- All four profiles are erased. The app only restores the active one: export the
  others first, under My profiles.
- One button goes back to Akko's official 5.02. It is downloaded from Akko and
  kept on your PC. This has never been tested on a real keyboard.
- If something goes very wrong, recovery may require opening the keyboard.
- The custom firmware has a single light color, with no effects.
- Close Akko Cloud Driver, including in the Windows tray.
- Use it at your own risk.

All the risks: https://github.com/sousalucasc/tac-utility#risks

LICENSES
- Firmware: GPL-3.0, based on libhmk. Text in GPL-3.0.txt.
  Source: https://github.com/sousalucasc/tac-utility/tree/v0.8.0/firmware
- Nunito Sans font: OFL. Text in OFL.txt.

Independent project, not affiliated with Akko or Wooting.

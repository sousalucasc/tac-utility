# Fontes

Consultadas em 24/12/2026. As cópias em `repos/` são de terceiros: ler antes de executar qualquer coisa.

| Projeto | Commit | Data | Licença | Uso |
|---|---|---|---|---|
| [Aliceria/tac75modding](https://github.com/Aliceria/tac75modding) | `a7e0593` | 2026-12-23 | GPL-3.0 | Fotos, SWD e matriz do TAC75 HE |
| [Aliceria/libhmk-for-tac75](https://github.com/Aliceria/libhmk-for-tac75) | `1981617` | 2026-12-23 | GPL-3.0 | Firmware aberto adaptado ao TAC75 HE |
| [peppapighs/libhmk](https://github.com/peppapighs/libhmk) | `1d2b2e2` | 2026-10-11 | GPL-3.0 | Firmware aberto original |
| [peppapighs/hmkconf](https://github.com/peppapighs/hmkconf) | `22884ba` | 2026-07-19 | GPL-3.0 | Configurador da libhmk |
| [L30k/akko-tac75-signalrgb](https://github.com/L30k/akko-tac75-signalrgb) | `8473818` | 2026-10-29 | MIT | Mapa dos LEDs, firmware 5.02 |
| [Boudbois2271/Magnetar](https://github.com/Boudbois2271/Magnetar) | `e3a7675` | 2026-12-01 | GPL-3.0 | Protocolo no TAC75 HE e diferença entre as variantes |
| [YaBulochka/akko-tac75-he-openrgb](https://github.com/YaBulochka/akko-tac75-he-openrgb) | `94136d4` | 2026-11-09 | ver arquivo | OpenRGB no TAC75 HE |
| [Kosoyo/keylab](https://github.com/Kosoyo/keylab) | `fa73cc6` | 2026-12-10 | sem arquivo de licença | App Windows para TAC75 HE |
| [echtzeit-solutions/monsgeek-akko-linux](https://github.com/echtzeit-solutions/monsgeek-akko-linux) | `b9bce32` | 2026-12-22 | sem arquivo de licença | Protocolo e hardware da plataforma |
| [PlayerintheBUG/monsgeek-m1v5-recovery](https://github.com/PlayerintheBUG/monsgeek-m1v5-recovery) | `53ee67e` | 2026-12-04 | MIT | Flash, boot e recuperação da plataforma |
| [dot-agi/ry5088-flasher](https://github.com/dot-agi/ry5088-flasher) | `2a7db6a` | 2026-06-16 | MIT | Gravação por USB na plataforma |
| [Krodity/fun60-custom-firmware](https://github.com/Krodity/fun60-custom-firmware) | `6fcd860` | 2026-10-03 | MIT | Firmware próprio na placa FUN60 |
| [headless-start/keylume](https://github.com/headless-start/keylume) | `0242d5b` | 2026-09-30 | MIT | Notas de firmware da plataforma |

## Documentos do chip

- [Datasheet AT32F405/402 V2.02](https://www.arterychip.com/download/DS/DS_AT32F405_402_V2.02_EN.pdf)
- [Manual de referência AT32F402/405 V2.02](https://www.arterychip.com/download/RM/RM_AT32F402_405_EN_V2.02.pdf)
- [SVD e biblioteca oficial](https://github.com/ArteryTek/AT32F402_405_Firmware_Library)

## Fabricante

- Firmware: `https://api2.rongyuan.tech:3816/download/fw_upgrade_file/2782_v502`
- Driver analisado: Akko Hub 5.51, instalado neste PC (`C:\ProgramData\AkkoHub\RyExe`)
- Switch: [Wooting Lekker Tikken Medium](https://wooting.io/product/wooting-lekker-tikken-medium-switch), curso de 4 mm

## Análise própria

- Medições e leituras do seu teclado em `dados/`.
- Desmontagem da 5.02 com Capstone, pelos scripts em `ferramentas/`.

O firmware oficial é da Akko/RongYuan: serve para estudo aqui, não para redistribuir.

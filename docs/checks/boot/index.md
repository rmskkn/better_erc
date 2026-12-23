# BOOT checks

The `BOOT` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AN2606** · ST, *Introduction to system memory boot mode on STM32 MCUs*, Rev 70 (2026). Activation patterns (§4.1, Table 2), hardware requirements and floating RX pins (§4.3), the STM32G0B1 bootloader (§50.1, Table 111). [st.com/an2606](https://www.st.com/resource/en/application_note/an2606-introduction-to-system-memory-boot-mode-on-stm32-mcus-stmicroelectronics.pdf)
- **AN5096** · ST, *Getting started with STM32G0 MCUs hardware development*, Rev 4 (2025). Boot configuration with `nBOOT_SEL` (§3, Table 3), boot pin only after reprogramming the option byte (§6.1.3). [st.com/an5096](https://www.st.com/resource/en/application_note/an5096-getting-started-with-stm32g0-series-hardware-development-stmicroelectronics.pdf)
- **RM0444** · ST, *STM32G0x1 reference manual*, Rev 6 (2024): `nBOOT_SEL` in FLASH_OPTR (§3.7.8). [st.com/rm0444](https://www.st.com/resource/en/reference_manual/rm0444-stm32g0x1-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)
- **ESP32** · Espressif, *ESP32 Series Datasheet* v5.3: boot configurations (§3), strapping timing (Table 3-2), boot mode (§3.1, Table 3-3), VDD_SDIO voltage from MTDI/GPIO12 (§3.2). [espressif.com/…/esp32_datasheet_en.pdf](https://www.espressif.com/sites/default/files/documentation/esp32_datasheet_en.pdf)
- **ESP32 checklist** · Espressif, *ESP Hardware Design Guidelines*, Schematic Checklist (ESP32): strapping pins, CHIP_PU RC delay, GPIO0 near the EMAC clock. [docs.espressif.com/…/schematic-checklist.html](https://docs.espressif.com/projects/esp-hardware-design-guidelines/en/latest/esp32/schematic-checklist.html)
- **esptool** · Espressif, *Boot Mode Selection* (ESP32): the DTR/RTS auto-reset circuit. [docs.espressif.com/…/boot-mode-selection.html](https://docs.espressif.com/projects/esptool/en/latest/esp32/advanced-topics/boot-mode-selection.html)
- **RP2350 HW** · Raspberry Pi, *Hardware design with RP2350*: QSPI_SS as the BOOTSEL strap (§3.1), supported flash chips and the bootrom's probe sequence (§3.3), buttons (§5.4). [datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf](https://datasheets.raspberrypi.com/rp2350/hardware-design-with-rp2350.pdf)
- **USB251xB** · Microchip, *USB251xB/xBi USB 2.0 Hi-Speed Hub Controller*, DS00001692C: configuration options (Table 5-1), SMBus configuration (§5.3), RESET_N (§5.5.1). [ww1.microchip.com/…/00001692C.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00001692C.pdf)
- **LAN8720A** · Microchip, *LAN8720A/LAN8720AI* datasheet, DS00002165B: configuration straps (§3.7), REGOFF on LED1 (§3.7.3), nINTSEL on LED2 (§3.7.4). [ww1.microchip.com/…/00002165B.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00002165B.pdf)
- **FPGA-TN-02039** · Lattice, *ECP5 and ECP5-5G sysCONFIG User Guide*, v2.5 (2026): dedicated sysCONFIG pins (§4.6: CFGMDN §4.6.1, PROGRAMN §4.6.2, INITN §4.6.3, DONE §4.6.4) and the pull-up notes under the pin table. [latticesemi.com/view_document?document_id=50462](https://www.latticesemi.com/view_document?document_id=50462)
- **UG470** · AMD, *7 Series FPGAs Configuration User Guide*, v1.17 (2023): mode pins, PROGRAM_B, INIT_B, DONE, PUDC_B. [docs.amd.com/v/u/en-US/ug470_7Series_Config](https://docs.amd.com/v/u/en-US/ug470_7Series_Config)
- **Wikipedia, Booting** · a readable overview. [en.wikipedia.org/wiki/Booting](https://en.wikipedia.org/wiki/Booting)

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`BOOT-1` Boot or strapping pin with no defined level at reset (no pull, no driver that is up at that moment)](boot-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-2` Strapping pin shared with a signal that another device may drive at reset: a UART bridge on ESP32 GPIO0, a card or display on an i.MX boot config pin, a PHY LED with a pull that changes its mode strap](boot-2.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-3` Strapping pin pulled to a mode the design does not want (STM32 BOOT0 high boots the ROM, ESP32 GPIO12 high selects 1.8 V flash)](boot-3.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-4` Boot pin wired but ignored by the factory option bytes or fuses (STM32G0 nBOOT_SEL): a programming step must enable it, say so in the bring-up notes](boot-4.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-5` No way to force the ROM bootloader (button, jumper, header pin) on a board updated in the field](boot-5.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-6` ROM bootloader interface not reachable from outside with the firmware dead: behind a hub, mux or shifter that only firmware configures ≈ LOGIC-5](boot-6.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-7` Boot memory on pins or a bus the ROM cannot boot from (QSPI flash on a non-boot CS, SD on a non-boot SDIO instance), or a flash whose command set the ROM's loader does not support](boot-7.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-8` Part strapped for a configuration that assumes a controller (a hub strapped for SMBus config powers up with every register at zero): fine only if that controller is always there first](boot-8.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOOT-9` Strapping pin shared with a peripheral signal without a series resistor between them: the peripheral loads the strap during the latch window, the strap must win](boot-9.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-10` FPGA configuration pins (mode select MSEL/CFG, nCONFIG/PROGRAM_B, nSTATUS/INIT_B, CONF_DONE/DONE, PUDC_B, nCE/nCEO) floating or without the pull-ups and pull-downs the configuration guide requires](boot-10.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOOT-11` Strapping pin that settles only after the reset releases: a capacitor on it, or on the gate of the transistor that sets it, still holds the other level when the chip reads it](boot-11.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

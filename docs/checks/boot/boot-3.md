# `BOOT-3` Strapping pin pulled to a mode the design does not want

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12, CFG-2 |

**Missing:** boot straps of ESP32 and other vendors' MCUs beyond STM32 and RP2350.

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The BOOT0 pin of STM32 MCUs that read it with the option bytes as delivered and QSPI_SS of the RP2350 (vendor pin data), and the resistors that set their level. Straps of other parts are not judged.

**What it catches.** A strap with a defined level that selects the wrong mode: STM32 BOOT0 pulled high (boots the ROM), ESP32 GPIO12 (MTDI) high (selects 1.8 V for VDD_SDIO), a PHY address strap giving two PHYs one address.

**Why it matters.** Wrong modes may not show in the lab: an ESP32 module with 3.3 V flash and GPIO12 pulled high starts its flash at 1.8 V and fails intermittently or not at all (ESP32 §3.2). A pull-up added for another function on a strap pin changes the boot mode silently.

**Example.** A 10 kΩ pull-up on ESP32 GPIO12, added because the pin was used as an SD card data line (SDIO wants pull-ups): MTDI = 1 at reset selects the internal 1.8 V LDO for VDD_SDIO, and a 3.3 V flash browns out.

**How to check.** better_erc (`erc_checks/src/boot/boot_3.rs`) takes the pins from the vendor's data (`NET-12`) and expects a chip that starts from its flash:

- BOOT0 is a finding when resistors hold it at `high_share` (70 %) of the rail or more, or it is on the rail. All resistors around the pin count, with those in parallel and a divider behind a series resistor. An I2C pull-up on `PB8-BOOT0` counts. 70 % is the VIH of most STM32 inputs (DS12110, Table 50). BOOT0 of the STM32H7 already reads high from 0.17 VDD + 0.6 V; a divider that ends between the two is `IO-16`'s.
- QSPI_SS of an RP2350 is a finding when `strong_pull_down` (10 kΩ) or less holds it low with no pull-up: low at reset starts the USB bootloader (RP2350 datasheet, "Check BOOTSEL").

A pin that a push-pull output, a transistor, a latching switch or a three-pin header between a rail and ground also sets is chosen on the board and not judged. A push button is open at power-up, so the resistors set the level. `strong_pull_down` is a chosen value: it is well under the 32 kΩ that the RP2350's own pull-up has at least (RP2350 datasheet, Table 1683).

**Fix.** Flip the pull, move the other function off the strap, or burn the eFuse/option byte that overrides the pin (ESP32 `EFUSE_SDIO_FORCE`, ESP32 §3.2).

**References.** ESP32 §3.1-3.2; esptool Boot Mode Selection; AN5096 Table 3.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOOT-3"]`, or for one run with `--set BOOT-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOOT-3.high_share` | 0.7 | share of the rail from which BOOT0 reads high, for a pin with a pull-up and a pull-down |
| `BOOT-3.strong_pull_down` | 10000 ohm | largest resistance to ground that holds a boot pin low against the chip's internal pull-up |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-3` reports on it.

### `boot-3_wrong_boot_level`

<div class="berc-sheet" markdown>
![The test schematic boot-3_wrong_boot_level](../../assets/schematics/boot-3_wrong_boot_level.svg#only-light){ width="2076" }
![The test schematic boot-3_wrong_boot_level](../../assets/schematics/boot-3_wrong_boot_level-dark.svg#only-dark){ width="2076" }
</div>

```text
  error      BOOT-3 #c8k    U2.94 BOOT0 is on /+3V3: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /+3V3, pin U2.94
                            U2.94 BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:6fa69df07173d5db
  error      BOOT-3 #yg0    U12.94 BOOT0 is pulled to /+3V3 by R16: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /KEY, pin U12.94
                            related: net /+3V3, part R16
                            U12.94 BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            R16 = 10 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:ab1097f58a18771c
  error      BOOT-3 #c93    U10.94 BOOT0 is pulled to /+3V3 by R10 and R11: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /LONG, pin U10.94
                            related: net /+3V3, part R10, part R11
                            U10.94 BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            R10 = 10 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            R11 = 1 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:8918d31bb876465b
  error      BOOT-3 #3c3    U11.94 BOOT0 is pulled to /+3V3 by R13: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /PAIR, pin U11.94
                            related: net /+3V3, part R13
                            U11.94 BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            R13 = 8.2 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:324027a37c025be9
  error      BOOT-3 #h8f    U4.60 ~{QSPI_SS} is pulled to /GND by R5: it is low at reset and the chip starts its USB bootloader instead of the flash
                            net /QSPI_SS1, pin U4.60
                            related: net /GND, part R5
                            U4.60 ~{QSPI_SS} at reset = low starts the USB bootloader (vendor MCU pin data)
                            R5 = 4.7 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: no pull-down: the chip's own pull-up starts the flash, a button to ground the bootloader
                            input in1:2a4ce481763dacb3
  error      BOOT-3 #kx9    U1.61 PB8-BOOT0 is pulled to /+3V3 by R1: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /SCL, pin U1.61
                            related: net /+3V3, part R1
                            U1.61 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            R1 = 2.2 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:c3b8fa69ae4e6f14
  error      BOOT-3 #qa8    U3.61 PB8-BOOT0 is pulled to /+3V3 by R3: BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash
                            net /STRAP, pin U3.61
                            related: net /+3V3, part R3
                            U3.61 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            R3 = 1 kΩ (sch boot-3_wrong_boot_level.kicad_sch)
                            fix: a pull-down on the pin, and a signal that idles high on another pin
                            input in1:641263db4c772398
```

BOOT-3 also fires on the test schematics of other checks: `boot-11_late_straps`, `boot-5_no_bootloader_entry`, `boot-7_flash_on_second_select`.

<!-- berc:generated-end -->

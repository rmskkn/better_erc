# `SER-19` SPI slave CS without a pull-up

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The active-low CS pins of SPI slaves, the pulls and drivers on their nets (also through one series part), the pulls inside the slave, and the reset state of the MCU pin.

**What it catches.** An SPI slave's CS that only GPIOs of an MCU or SoC drive, on a net with no fitted pull resistor.

**Why it matters.** While the host is in reset, booting or being reprogrammed, its CS pins are inputs. A floating CS lets the slave see SCK and MOSI noise as commands: a flash can receive a stray write-enable and erase; with a shared MISO a second slave answers while the boot ROM reads its own flash. The flash datasheet asks for CS to follow VCC at power-up and power-down for the same reason.

**Example.** A W25Q128JV as a data flash next to the boot flash of an ESP32-S3: during the ROM's flash read at boot the second flash's `/CS` floats and it answers, the ROM reads garbage and the chip boot-loops depending on humidity.

**How to check.** For each CS pin of an SPI slave, look for a resistor to a rail and for what else drives the net. Reported when only GPIOs do, and no source says that they drive or pull in reset. Without part data for the MCU, the finding assumes that its GPIOs are inputs in reset and is an estimate. Not reported: a slave with a pull-up inside or whose data allows an open CS, a dedicated select output of the host, an FPGA pin (its pull-ups during configuration are a setting), a CS that logic drives, and a CS that nothing drives (`IO-1`).

**Fix.** A 10-100 kΩ pull-up per CS to the slave's supply.

**References.** W25Q128JV §4.1, §6.5 (pull-up on /CS); Wikipedia, Serial Peripheral Interface "Multidrop configuration" (caveat on SS at initialisation); PJRC SPI (step 1, pull-up resistors).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-19` reports on it.

### `ser-19_chip_select_pull_up`

<div class="berc-sheet" markdown>
![The test schematic ser-19_chip_select_pull_up](../../assets/schematics/ser-19_chip_select_pull_up.svg#only-light){ width="2528" }
![The test schematic ser-19_chip_select_pull_up](../../assets/schematics/ser-19_chip_select_pull_up-dark.svg#only-dark){ width="2528" }
</div>

```text
  warning    SER-19 #vae    U2.1 (~{CS}) on /CS_FLASH has no pull-up: only U1.7 (PA0) drives it, so it floats until firmware runs and the slave may take noise on the bus as commands (estimate)
                            net /CS_FLASH, pin U2.1
                            related: pin U1.7
                            U1.7 = not driven in reset (assumed a GPIO is an input from reset until firmware sets it)
                            U2.1 = may not be left open (GD25Q128E sections 8.3 p. 40 and 8.5 p. 42, open pin p. 5 note 1) (partdb builtin:gigadevice/gd25q128e.toml GD25Q128E)
                            fix: a pull-up of 10-100 kΩ from the chip select to the slave's supply
  warning    SER-19 #1fx    U6.1 (CS) on /CS_NOT_FITTED has no pull-up: only U1.11 (PA4) drives it, so it floats until firmware runs and the slave may take noise on the bus as commands (estimate)
                            net /CS_NOT_FITTED, pin U6.1
                            related: pin U1.11
                            U1.11 = not driven in reset (assumed a GPIO is an input from reset until firmware sets it)
                            fix: a pull-up of 10-100 kΩ from the chip select to the slave's supply
  warning    SER-19 #g9r    U3.1 (CS) on /CS_SENSOR has no pull-up: only U1.8 (PA1) drives it, so it floats until firmware runs and the slave may take noise on the bus as commands (estimate)
                            net /CS_SENSOR, pin U3.1
                            related: pin U1.8
                            U1.8 = not driven in reset (assumed a GPIO is an input from reset until firmware sets it)
                            fix: a pull-up of 10-100 kΩ from the chip select to the slave's supply
```

SER-19 also fires on the test schematics of other checks: `ana-2_clock_beside_analog`, `bkf-1_switched_domain`, `dbg-5_silent_flags`, `leak-2_pins_into_other_domains`.

<!-- berc:generated-end -->

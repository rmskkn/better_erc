# `MEM-4` SPI / QSPI flash WP#, HOLD# or RESET# floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The write-protect, hold and reset pins of SPI flash parts, what is on their nets, and part data: whether the pin may be left open and whether the part pulls it.

**What it catches.** A serial NOR flash whose /WP (IO2), /HOLD (IO3) or /RESET pin has no driver, pull or tie on the board, when the datasheet does not allow it to be left open.

**Why it matters.** /HOLD low while /CS is low pauses the device: its output goes high-impedance and clock and data are ignored, so a floating /HOLD that drifts low makes reads return garbage at random. /WP low together with the status register's protect bits locks writes. In quad mode the two pins are data lines IO2/IO3 and the host drives them, but only during quad transfers: in the single-bit phase of the boot ROM, or with a part ordered with the Quad Enable bit cleared, they are /WP and /HOLD again and float. Whether a floating pin matters depends on the exact part: on the W25Q128JV the "IQ" ordering code ships with QE = 1 (no /HOLD function), the "IM" code with QE = 0 (/HOLD active); the dedicated /RESET pin of the SOIC-16 and TFBGA packages has an internal pull-up and may float.

**Example.** A board reads a GD25Q128E over plain SPI, with /WP and /HOLD not connected. The datasheet asks for a pull-up on both. The floating /HOLD pauses the flash whenever it drifts low, and reads fail on some boards only.

**How to check.** For each flash, the /WP, /HOLD and /RESET pins must reach a rail directly or through a resistor, or reach a pin of the host. Reported only for a part whose data says that the pin must not be left open; a part without data, or with a pull inside, is not reported. A pin on the host is not reported either: it is a quad data line, or a GPIO that firmware sets. Whether its level is defined during the boot ROM's single-bit reads is left to review.

**Fix.** 10 kΩ pull-ups on /WP and /HOLD to the flash VCC even when they are also IO2/IO3 to a quad host, or tie them to VCC in single-bit designs; /RESET to VCC or a reset GPIO. The /CS pull-up the flash wants at power-up is `SER-19`.

**References.** GD25Q128E Rev. 1.2 p. 5 (notes on CS#, WP# and HOLD#); W25Q128JV §4.3 (/WP), §4.4 (/HOLD), §4.6 and §6.4 (/RESET, internal pull-up), §7.1.4 (Quad Enable, IQ vs IM ordering codes), §4.1 (/CS must track VCC at power-up); RP2350 HW design §3.1 (QSPI flash wired directly, the QSPI_SS pull-up).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-4` reports on it.

### `mem-4_flash_control_pins`

<div class="berc-sheet" markdown>
![The test schematic mem-4_flash_control_pins](../../assets/schematics/mem-4_flash_control_pins.svg#only-light){ width="2581" }
![The test schematic mem-4_flash_control_pins](../../assets/schematics/mem-4_flash_control_pins-dark.svg#only-dark){ width="2581" }
</div>

```text
  error      MEM-4 #489     U2.3 (~{WP}/IO_{2}) and U2.7 (~{HOLD}/~{RESET}/IO_{3}) float: a low write protect can lock the status register, a low hold pauses the flash in the middle of a read
                            part U2, pin U2.3, pin U2.7
                            U2.3 = may not be left open (GD25Q128E sections 8.3 p. 40 and 8.5 p. 42, open pin p. 5 note 2) (partdb builtin:gigadevice/gd25q128e.toml GD25Q128E)
                            U2.7 = may not be left open (GD25Q128E sections 8.3 p. 40 and 8.5 p. 42, open pin p. 5 note 2) (partdb builtin:gigadevice/gd25q128e.toml GD25Q128E)
                            fix: a 10 kΩ pull-up from each pin to the flash's supply, or a direct connection when quad mode is not used
  error      MEM-4 #bny     U6.7 (~{HOLD}/~{RESET}/IO_{3}) floats: a low hold pauses the flash in the middle of a read
                            part U6, pin U6.7
                            U6.7 = may not be left open (GD25Q128E sections 8.3 p. 40 and 8.5 p. 42, open pin p. 5 note 2) (partdb builtin:gigadevice/gd25q128e.toml GD25Q128E)
                            fix: a 10 kΩ pull-up from each pin to the flash's supply, or a direct connection when quad mode is not used
```

<!-- berc:generated-end -->

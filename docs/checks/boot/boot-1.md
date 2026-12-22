# `BOOT-1` Boot or strapping pin with no defined level at reset

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-9, NET-12 |

**Missing:** boot straps of ESP32 and other vendors' MCUs; STM32C5, G5, H7R/S, WBA, MP and N6.

**Data it needs:** graph, part classes, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** The BOOT0 pin of STM32 MCUs that read it with the option bytes as delivered (vendor pin data), and the resistors, outputs, switches and headers on its net. Straps of other parts are not judged.

**What it catches.** A pin that a part samples at reset to choose its boot mode or configuration (BOOT0, ESP32 GPIO0/2/5/12/15, RP2350 QSPI_SS, i.MX BOOT_CFG, FPGA mode pins) with no pull and no driver that is already valid at that moment.

**Why it matters.** The value is latched once, during a window of about a millisecond after reset (ESP32: hold time 1 ms after CHIP_PU, Table 3-2); a floating pin is latched at whatever it shows then. The board boots most of the time and occasionally lands in the ROM bootloader or the wrong flash voltage, which is hard to reproduce.

**Example.** An STM32 with BOOT0 left unconnected "because the option bytes ignore it": with factory option bytes the pin is used (STM32F1 and F4; on the G0 only once `nBOOT_SEL` is 0, AN5096 Table 3), and the board starts the ROM bootloader on every second power-up.

**How to check.** better_erc (`erc_checks/src/boot/boot_1.rs`) takes the BOOT0 pins from the vendor's data (`NET-12`). Such a pin is a finding when no resistor joins it to a rail or ground and no other part can hold it:

- Buttons, two-pin headers, test points, capacitors, inputs and the GPIOs of other MCUs hold nothing at reset.
- A push-pull output, a transistor, a switch between a rail and ground, or a three-pin header between a rail and ground does, and the pin is left alone.

A pin that the family ignores as delivered (`PA14-BOOT0` of an STM32G0 or C0, where `nBOOT_SEL` is 1) may stay open.

**Fix.** An explicit pull per strap, at the value the design wants (`BOOT-3`).

**References.** ESP32 §3, Table 3-2; AN5096 §3; AN2606 §4.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-1` reports on it.

### `boot-1_floating_boot_pin`

<div class="berc-sheet" markdown>
![The test schematic boot-1_floating_boot_pin](../../assets/schematics/boot-1_floating_boot_pin.svg#only-light){ width="1979" }
![The test schematic boot-1_floating_boot_pin](../../assets/schematics/boot-1_floating_boot_pin-dark.svg#only-dark){ width="1979" }
</div>

```text
  error      BOOT-1 #0c6    U1.94 BOOT0 is open: it floats while the chip reads it at reset, and a high level does not start the flash
                            pin U1.94
                            U1.94 BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            fix: a pull-down of about 10 kΩ to start from the flash
  error      BOOT-1 #x24    U2.61 PB8-BOOT0 goes only to SW1 and TP1, with no pull: it floats while the chip reads it at reset, and a high level does not start the flash
                            pin U2.61
                            related: part SW1, part TP1
                            U2.61 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            fix: a pull-down of about 10 kΩ to start from the flash
  error      BOOT-1 #tc4    U3.61 PB8-BOOT0 goes only to J1, with no pull: it floats while the chip reads it at reset, and a high level does not start the flash
                            pin U3.61
                            related: part J1
                            U3.61 PB8-BOOT0 at reset = BOOT0, read with the option bytes as delivered (vendor MCU pin data)
                            fix: a pull-down of about 10 kΩ to start from the flash
```

BOOT-1 also fires on the test schematics of other checks: `i2c-10_non_equal_pull_ups`, `i2c-1_no_pull_ups`, `i2c-2_multiple_pull_ups`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `lib-7_hidden_reset_function`, `mux-4_reset_pin_as_gpio`.

<!-- berc:generated-end -->

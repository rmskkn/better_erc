# `BOOT-5` No way to force the ROM bootloader on a board updated in the field

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-12 |

**Missing:** boot pins of ESP32 and other MCUs beyond STM32 and RP2350.

**Data it needs:** graph, part classes, rails, pin roles, pin functions, signal following, project file: intent.field_updatable.

<!-- berc:facts-end -->

**Looks at.** The BOOT0 pin of STM32 MCUs that read it with the option bytes as delivered and QSPI_SS of the RP2350 (vendor pin data), with everything on their nets. Only for a project file that sets `field_updatable = true` under `[intent]`.

**What it catches.** A controller with a ROM bootloader whose entry condition (a boot pin, QSPI_SS low, GPIO0 low) cannot be reached from outside: no button, no jumper, no header pin, no test pad.

**Why it matters.** Firmware that boots and hangs before its own update code runs can only be fixed through the ROM. Without a way to force it, every such board needs a debug probe or a return.

**Example.** An RP2350 board has no BOOT button, but a header pin goes through series resistors to QSPI_SS: shorting it to the GND pin next to it while plugging in starts the RP2350's USB bootloader. The RP2350 reference design uses a button on QSPI_SS through 1 kΩ (RP2350 HW §3.1, §5.4).

**How to check.** better_erc (`erc_checks/src/boot/boot_5.rs`) runs when the project file says that the board is updated in the field:

```toml
[intent]
field_updatable = true
```

It follows each boot pin through resistors and reports it when nothing there can set the level that starts the ROM bootloader. A way to set it is any of these: a button, a jumper, a connector pin, a test point, a transistor, a diode to another signal, or a pin of another chip that is not an input. Pads of a button, jumper, connector or test point that is not fitted count too, and so does a part of unknown class. A flash memory's chip select on QSPI_SS is an input and is no way in.

An open BOOT0 pin is `BOOT-1`'s, a pin already pulled to the bootloader's level is `BOOT-3`'s. A part that ignores its boot pin as delivered is not judged: its firmware enters the ROM.

**Fix.** A button or a pad pair on the boot pin, through a resistor so it can override the pin's normal use.

**References.** RP2350 HW §3.1, §5.4; ESP32 §3.1; AN2606 §4.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-5` reports on it.

### `boot-5_no_bootloader_entry`

<div class="berc-sheet" markdown>
![The test schematic boot-5_no_bootloader_entry](../../assets/schematics/boot-5_no_bootloader_entry.svg#only-light){ width="2330" }
![The test schematic boot-5_no_bootloader_entry](../../assets/schematics/boot-5_no_bootloader_entry-dark.svg#only-dark){ width="2330" }
</div>

```text
  suggestion BOOT-5 #1z5    U1.94 BOOT0 goes only to C1 and R1: nothing on the board can hold it high at reset to start the ROM bootloader, so a unit whose update fails in the field needs a debug probe
                            pin U1.94
                            related: part C1, part R1
                            U1.94 BOOT0 at reset = high starts the ROM bootloader (vendor MCU pin data)
                            intent.field_updatable = true (project boot-5_no_bootloader_entry.berc.toml intent.field_updatable)
                            fix: a button, or a pair of pads, that joins the pin to its supply through a resistor of about 1 kΩ
  suggestion BOOT-5 #f05    U2.60 ~{QSPI_SS} goes only to R2 and U9: nothing on the board can hold it low at reset to start the ROM bootloader, so a unit whose update fails in the field needs a debug probe
                            pin U2.60
                            related: part R2, part U9
                            U2.60 ~{QSPI_SS} at reset = low starts the ROM bootloader (vendor MCU pin data)
                            intent.field_updatable = true (project boot-5_no_bootloader_entry.berc.toml intent.field_updatable)
                            fix: a button, or a pair of pads, that joins the pin to ground through a resistor of about 1 kΩ
  suggestion BOOT-5 #tzc    U3.94 BOOT0 is on /GND: nothing on the board can hold it high at reset to start the ROM bootloader, so a unit whose update fails in the field needs a debug probe
                            pin U3.94
                            related: net /GND
                            U3.94 BOOT0 at reset = high starts the ROM bootloader (vendor MCU pin data)
                            intent.field_updatable = true (project boot-5_no_bootloader_entry.berc.toml intent.field_updatable)
                            fix: a button, or a pair of pads, that joins the pin to its supply through a resistor of about 1 kΩ
```

<!-- berc:generated-end -->

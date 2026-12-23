# `SER-21` USB-UART bridge RTS/DTR wired to boot and reset, or not

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-7 |

**Missing:** miswired transistor circuits, bridges whose pin names lack RTS and DTR (FT2232).

**Data it needs:** graph, part classes, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** USB-UART bridges by the names of their pins (USB data, TXD, RXD, RTS, DTR), what RTS and DTR reach through resistors and diodes, the UART of an MCU's ROM bootloader (part data), and the texts on the sheets.

**What it catches.** A bridge whose RTS or DTR sets the reset of an MCU with no transistor or capacitor in between, and a bridge on the UART of an MCU's ROM bootloader with RTS and DTR both open and no text on the sheets that mentions them or the bootloader.

**Why it matters.** With auto-programming the flashing tool resets the chip into its bootloader by itself; without it someone presses two buttons for every flash. Wired naively it bites: some terminal programs and the Linux serial driver assert RTS and DTR when a port opens, holding the MCU in reset, which is why Espressif's circuit uses two transistors so that both asserted together do not reset. And the ROM bootloader drives its own UART pins, which matters when they double as something else (PA9 of the STM32G0B1 is USART1_TX in its ROM bootloader).

**Example.** An ESP32-C3 board with a CP2102N: DTR to GPIO9 (boot) and RTS to EN directly, no transistor pair; opening the port in a terminal with hardware flow control on holds the chip in reset, and the board "does not boot when the serial monitor is open".

**How to check.** better_erc lists both cases as candidates, and a reviewer decides which is intended. The second case needs part data on the MCU's bootloader. Not covered: a transistor circuit that is wired wrongly, and a bridge whose pin names do not state RTS or DTR, such as a multi-protocol one.

**Fix.** Either Espressif's two-transistor circuit (or the vendor's equivalent), or a note on the sheet that RTS/DTR are deliberately left unconnected and how to enter the bootloader by hand.

**References.** esptool boot mode, "Automatic Bootloader"; CP2102N §4.3.11 (Modem Control, DTR); AN2606 Table 112 (STM32G0B1 ROM bootloader pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-21` reports on it.

### `ser-21_modem_lines`

<div class="berc-sheet" markdown>
![The test schematic ser-21_modem_lines](../../assets/schematics/ser-21_modem_lines.svg#only-light){ width="2952" }
![The test schematic ser-21_modem_lines](../../assets/schematics/ser-21_modem_lines-dark.svg#only-dark){ width="2952" }
</div>

```text
  suggestion SER-21 #5dv    U1.7 (~{RTS}) sets the reset U2.3 (EN) of U2 without a transistor, and U1.8 (~{DTR}) the boot pin U2.25 (IO0): a terminal program or driver that asserts the line when it opens the port holds U2 in reset
                            part U1, part U2
                            related: pin U1.7, pin U1.8, pin U2.3, pin U2.25
                            fix: two transistors crossed between RTS and DTR, so that both asserted together do nothing, or a capacitor in series with a pull-up for a pulse
  suggestion SER-21 #n4d    U3 is on USART1, where the ROM bootloader of U4 listens, but U3.7 (~{RTS}) and U3.8 (~{DTR}) go nowhere and no note says why: a flashing tool cannot start the bootloader by itself
                            part U3, part U4
                            related: pin U3.7, pin U3.8, pin U4.29, pin U4.32
                            U4 ROM bootloader listens on = USART1 (datasheet AN2606 table 112 p. 270, TX push-pull with a pull-up)
                            fix: RTS and DTR to the reset and boot pins through the maker's transistor circuit, or a note on the sheet that they are left open and how to enter the bootloader by hand
```

<!-- berc:generated-end -->

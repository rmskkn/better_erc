# `SER-1` USART TX connected to TX

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, rails, signal following. **Folds in:** [`MUX-1`](../mux/mux-1.md).

<!-- berc:facts-end -->

**Looks at.** The UART pins of MCUs, SoCs, FPGAs and other ICs, from the vendor's pin data or the pin names, and the lines that join them over series resistors, jumpers, switches and translators.

**What it catches.** A UART line between two ICs with only TX pins on it, or only RX pins: TX of one part wired to TX of the other instead of to RX.

**Why it matters.** UART is point to point and each side names its pins from its own view: TX is an output, RX an input. TX to TX puts two push-pull outputs against each other (both idle high, so it often survives, but every start bit is a short) and leaves both receivers without a driver. The link is simply dead, and the only fix on a built board is two cut traces and two wires.

**Example.** An ESP32-C3 module next to a GPS receiver (u-blox MAX-M10S): the schematic nets are named `GPS_TX`/`GPS_RX` from the MCU's view on one sheet and from the GPS's view on the other, and the two `GPS_TX` labels join U1 TXD0 to the GPS TXD.

**How to check.** better_erc (`erc_checks/src/ser/ser_1.rs`) takes an MCU's pin for TX or RX when the vendor's data (`NET-12`) gives it only that UART signal, and any other pin by its name (`TXD`, `U0TXD`, `USART1_TX`). Some modems name their pins from the host's side: a pin whose electrical type says the opposite of its name is not judged, and one without a direction makes the finding an estimate. Also not judged: a line with another pin that could drive or listen, RX pins that a connector or a transistor may drive, and pins that any PIO program can use. The pins of RS-485, RS-232, LIN and CAN transceivers are compared by [LVL-14](../lvl/lvl-14.md) and [SER-7](ser-7.md). The direction of a connector's pins is not known, so a UART that leaves the board is not judged.

**Fix.** Cross the lines (TX to RX). Name nets after the driver (`MCU_TX` → `GPS_RXD`), or by direction (`MCU_TO_GPS`). Some UARTs can swap the pins in silicon (STM32 `USART_CR2.SWAP`): if the design relies on that, note it on the sheet and waive the finding.

**References.** Wikipedia, UART "Transmitting and receiving serial data"; AoE3 chapter 14.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-1` reports on it.

### `ser-1_uart_not_crossed`

<div class="berc-sheet" markdown>
![The test schematic ser-1_uart_not_crossed](../../assets/schematics/ser-1_uart_not_crossed.svg#only-light){ width="3855" }
![The test schematic ser-1_uart_not_crossed](../../assets/schematics/ser-1_uart_not_crossed-dark.svg#only-dark){ width="3855" }
</div>

```text
  error      SER-1 #86r     UART TX meets TX: U1.13 (PA2) and U2.3 (TXD) both drive the line, and no RX listens
                            net /LINK1_A, net /LINK1_MCU_A, part U1, part U2
                            related: pin U1.13, pin U2.3
                            U1.13 (PA2) = TX (vendor MCU pin data)
                            U2.3 (TXD) = TX (sch ser-1_uart_not_crossed.kicad_sch)
                            fix: cross the UART: TX of one part to RX of the other
  error      SER-1 #wam     UART RX meets RX: U1.14 (PA3) and U2.4 (RXD) both listen, and no TX drives the line
                            net /LINK1_B, net /LINK1_MCU_B, part U1, part U2
                            related: pin U1.14, pin U2.4
                            U1.14 (PA3) = RX (vendor MCU pin data)
                            U2.4 (RXD) = RX (sch ser-1_uart_not_crossed.kicad_sch)
                            fix: cross the UART: TX of one part to RX of the other
  error      SER-1 #7fc     UART TX meets TX: U4.3 (TXD) and U5.3 (TXD0) both drive the line, and no RX listens (estimate) (also MUX-1)
                            net /LINK3_A, part U4, part U5
                            related: pin U4.3, pin U5.3
                            U4.3 (TXD) = TX (assumed a part names its UART pins from its own side)
                            U5.3 (TXD0) = TX (derived the function in the pin's name)
                            fix: cross the UART: TX of one part to RX of the other
  error      SER-1 #ae5     UART RX meets RX: U4.4 (RXD) and U5.4 (RXD0) both listen, and no TX drives the line (estimate) (also MUX-1)
                            net /LINK3_B, part U4, part U5
                            related: pin U4.4, pin U5.4
                            U4.4 (RXD) = RX (assumed a part names its UART pins from its own side)
                            U5.4 (RXD0) = RX (derived the function in the pin's name)
                            fix: cross the UART: TX of one part to RX of the other
```

SER-1 also fires on the test schematics of other checks: `dbg-11_uart_spi_resistors`, `mux-1_swapped_signals`, `ser-21_modem_lines`.

<!-- berc:generated-end -->

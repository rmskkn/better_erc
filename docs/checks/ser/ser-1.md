# `SER-1` USART TX connected to TX

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** UART pin roles on both parts (TX, RX).

**What it catches.** A UART link where the TX pin of one part is wired to the TX pin of the other (and RX to RX), instead of TX to RX.

**Why it matters.** UART is point to point and each side names its pins from its own view: TX is an output, RX an input. TX to TX puts two push-pull outputs against each other (both idle high, so it often survives, but every start bit is a short) and leaves both receivers without a driver. The link is simply dead, and the only fix on a built board is two cut traces and two wires.

**Example.** An ESP32-C3 module next to a GPS receiver (u-blox MAX-M10S): the schematic nets are named `GPS_TX`/`GPS_RX` from the MCU's view on one sheet and from the GPS's view on the other, and the two `GPS_TX` labels join U1 TXD0 to the GPS TXD.

**How to check.** Find UART pins by their role (pin name or alternate function, `NET-7`, `NET-12`); a net with two UART outputs, or two UART inputs and no output, is the finding. A USB-UART bridge, a transceiver (RS-232, RS-485) or a connector counts as the other side; a connector needs its documented direction (`CFG-2`).

**Fix.** Cross the lines (TX to RX). Name nets after the driver (`MCU_TX` → `GPS_RXD`), or by direction (`MCU_TO_GPS`); where pins can be swapped in silicon (STM32 `USART_CR2.SWAP`) note it on the sheet.

**References.** Wikipedia, UART "Transmitting and receiving serial data"; AoE3 chapter 14.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

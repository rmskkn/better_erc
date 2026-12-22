# `BOOT-6` ROM bootloader interface not reachable from outside with the firmware dead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-10, NET-12, NET-13 |

<!-- berc:facts-end -->

**Looks at.** Bootloader interfaces, what lies on the way out.

**What it catches.** The ROM bootloader's interface (USB DFU, a UART, CAN) reaching the connector only through a part that firmware must configure first: a hub, a mux, a level shifter, a PHY.

**Why it matters.** The ROM runs with the board in its reset defaults. Any part between the controller and the outside that needs configuration, a GPIO level or a released reset stays in its default, and the ROM talks into nothing (`LOGIC-5`).

**Example.** An STM32G0B1's USB goes through a USB2514B hub, strapped for SMBus configuration (USB251xB Table 5-1) and held in reset by a pull-down after every MCU reset. The ROM's USB DFU runs and never reaches the host. A ULPI PHY on the pins of the ROM's USB interface has the same shape: it must stay in reset for the built-in bootloader to work.

**How to check.** From each bootloader interface (`NET-12`), follow the signal to the connectors (`NET-10`, across boards with `NET-13`) and check every part on the way in its reset-default state (`NET-8`): a switch's default position, a hub's strap mode, a translator's OE pull.

**Fix.** A path that works with the controller in reset: a default-on mux position, a strap that makes the hub work alone, or a separate connector for the ROM's interface.

**References.** AN2606 §4.3, §50.1; USB251xB §5.3.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

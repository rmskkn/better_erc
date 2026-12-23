# `BOOT-6` ROM bootloader interface not reachable from outside with the firmware dead

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-8, NET-10, NET-12, NET-13 |

**Missing:** parts on the way without supply, a switch whose default is the wrong throw, paths over a second board, MCUs without `rom_interface` data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`LOGIC-5`](../logic/logic-5.md).

<!-- berc:facts-end -->

**Looks at.** The interfaces that the ROM bootloader of an MCU listens on (part data, for the families that have it), the connectors, test points, other controllers and transceivers that each one reaches, and the enable, output enable, standby and reset pins and the configuration straps of the parts on the way.

**What it catches.** An MCU whose ROM bootloader has no way out of the board while the firmware does not run. Each interface that is wired to a connector goes through a part that only this firmware wakes or configures: a USB hub held in reset or strapped to wait for its configuration, or a switch or translator with its outputs off.

**Why it matters.** The ROM runs with the board in its reset defaults. Any part between the controller and the outside that needs configuration, a GPIO level or a released reset stays in its default, and the ROM talks into nothing (`LOGIC-5`).

**Example.** An STM32G0B1's USB goes through a USB2514B hub, strapped for SMBus configuration (USB251xB Table 5-1) and held in reset by a pull-down after every MCU reset. The ROM's USB DFU runs and never reaches the host. A ULPI PHY on the pins of the ROM's USB interface has the same shape: it must stay in reset for the built-in bootloader to work.

**How to check.** From each bootloader interface, better_erc follows all lines together through series parts, switches, translators and USB hubs. A part on the way does not work if a pull holds its enable or reset at the off level and only pins of the same MCU can change that, or if its straps make it wait for a controller and the MCU is the only one on the bus. One interface that gets out is enough. An interface that reaches nothing is taken as not used, and so is a transceiver that is in standby until the firmware wakes it, which is the safe default (`SER-15`). Not covered: a part on the way whose supply is off, a switch whose default position is the wrong one, and the way over a second board.

**Fix.** A path that works with the controller in reset: a default-on mux position, a strap that makes the hub work alone, or a separate connector for the ROM's interface.

**References.** AN2606 §4.3, §50.1; USB251xB §5.3.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-6` reports on it.

### `boot-6_blocked_bootloader`

<div class="berc-sheet" markdown>
![The test schematic boot-6_blocked_bootloader](../../assets/schematics/boot-6_blocked_bootloader.svg#only-light){ width="2961" }
![The test schematic boot-6_blocked_bootloader](../../assets/schematics/boot-6_blocked_bootloader-dark.svg#only-dark){ width="2961" }
</div>

```text
  error      BOOT-6 #tsm    no host reaches the ROM bootloader of U1 while its firmware does not run: its only way out is USB through U6, and R1 holds U6.26 (RESET_N) low until U1.1 (PC13) drives it
                            part U1
                            related: part R1, part U6, pin U1.1, pin U1.33, pin U1.34, pin U6.26
                            U1 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
  error      BOOT-6 #ndf    no host reaches the ROM bootloader of U2 while its firmware does not run: its only way out is USB through U7, and R2 holds U7.6 (~{OE}) high until U2.1 (PC13) drives it
                            part U2
                            related: part R2, part U7, pin U2.1, pin U2.33, pin U2.34, pin U7.6
                            U2 ROM bootloader listens on = USB (datasheet AN2606 table 112 p. 272)
                            fix: a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader
```

<!-- berc:generated-end -->

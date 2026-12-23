# `LOGIC-5` Dependency loops in bring-up, update or recovery

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-8, NET-10, NET-12 |

**Missing:** supplies switched by a transistor or load switch, clocks a chip configures for itself, configuration memories.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, power states. **Folds in:** [`SEQ-2`](../seq/seq-2.md).

<!-- berc:facts-end -->

**Looks at.** The reset pins of MCUs, SoCs and FPGAs, the enables of the converters that supply them, their debug ports, the pulls on all of these and the pins that can drive them.

**What it catches.** Part A only works once part B has set it up, while B needs A to start or recover. Three forms: a controller that has to turn on its own supply, controllers that hold each other in reset or without supply, and a debug port that leaves the board only through a part that the controller's own firmware has to turn on. The same loop on the interface of a ROM bootloader is `BOOT-6`.

**Why it matters.** Recovery paths are tested last, often never: flashing works through the debugger on the bench, so nobody notices that the field update path depends on the firmware it is meant to replace. The same shape appears with supervisors powered by what they supervise, PHYs or clocks configured by the chip they serve, configuration memories written through the bus they configure, and muxes or level shifters on a programming path driven by the target.

**Example.** An STM32G0B1's only USB path goes through a USB hub strapped for SMBus configuration: out of reset the hub waits for the MCU to configure it and does not attach before (USB251xB §5.3), and the hub's `RESET_N` has a pull-down. After any MCU reset the hub is held in reset, so the ROM bootloader's USB DFU (AN2606 §50.1) runs but never reaches the host. A jump into the ROM without a reset, hub left running, enumerates fine. The way out is a pull-up on the hub's reset and a mux that puts the MCU's USB on the connector directly.

**How to check.** better_erc notes what each controller waits for: a reset or the enable of its only supply that a pull holds at the off level, with no driver but ports of another controller or its own. A loop of such waits is a candidate, and so is a debug port whose data and clock lines reach a connector only through a switch or translator that is off by default. A button, a connector, a diode or a transistor on the line counts as another way to start. Not covered: supplies switched by a transistor or a load switch, clocks that a chip configures for itself, and configuration memories behind the part they configure. A reviewer decides whether a candidate is real.

**Fix.** Make the recovery path work with the part in reset: straps or pulls that put the in-between parts in a working default, a direct path for the ROM bootloader, or an independent programming connector.

**References.** USB251xB Table 5-1, §5.3; AN2606 §50.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LOGIC-5` reports on it.

### `logic-5_waiting_controllers`

<div class="berc-sheet" markdown>
![The test schematic logic-5_waiting_controllers](../../assets/schematics/logic-5_waiting_controllers.svg#only-light){ width="2929" }
![The test schematic logic-5_waiting_controllers](../../assets/schematics/logic-5_waiting_controllers-dark.svg#only-dark){ width="2929" }
</div>

```text
  error      LOGIC-5 #eny   U1 waits for its own firmware and never starts: R1 holds U2.3 (EN) low until U1.6 (PA0) drives it, which leaves U1 without a supply
                            part U1
                            related: part R1, part U2, pin U1.6, pin U2.3
                            fix: a pull to the level that lets the controller start, or a start by something else such as a button or a supervisor
  error      LOGIC-5 #p2h   U3 and U4 wait for each other's firmware and never start: R2 holds U3.3 (~{RESET}) low until U4.6 (PA0) drives it, which leaves U3 in reset and R3 holds U4.3 (~{RESET}) low until U3.6 (PA0) drives it, which leaves U4 in reset
                            part U3, part U4
                            related: part R2, part R3, pin U3.3, pin U3.6, pin U4.3, pin U4.6
                            fix: a pull to the level that lets the controller start, or a start by something else such as a button or a supervisor
  error      LOGIC-5 #k22   the debug port of U5, U5.4 (SWDIO) and U5.5 (SWCLK), leaves the board only through U7, which the firmware of U5 has to turn on: R4 holds U7.6 (~{OE}) high until U5.6 (PA0) drives it. Without working firmware no probe reaches U5
                            part U5, part U7
                            related: part R4, pin U5.4, pin U5.5, pin U5.6, pin U7.6
                            fix: a pull that keeps the part on the debug lines on, or a debug connector in front of it
```

<!-- berc:generated-end -->

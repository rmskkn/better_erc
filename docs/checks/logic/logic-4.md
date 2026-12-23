# `LOGIC-4` Total IO current per IC or bank

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-8, IMP-10 |

**Missing:** limits per bank or supply pin, loads of unknown resistance.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The absolute maximum of the current that all pins of an MCU source or sink together (the part database), the LEDs and resistors between its outputs and the rails, the rail voltages, and the forward voltages of the LEDs (the part database, else their colour).

**What it catches.** The sum of the currents that an MCU's pins source or sink at the same time exceeding the total for the part, although each pin stays within its own limit.

**Why it matters.** Datasheets limit not just each pin but the total through the supply and ground pins: the STM32G0B1 allows 15 mA per pin but 80 mA sourced by all IOs together (STM32G0B1 Table 22). Beyond that, VOH and VOL move out of spec on every pin of the bank, and the bond wires and on-chip supply rail degrade.

**Example.** Eight red LEDs with 82 Ω from one STM32G0B1 to ground: 13.4 mA each at 3.3 V and 107 mA together, above the 80 mA total, although no pin is above 15 mA.

**How to check.** For each part with `io_source_total` or `io_sink_total` in the [part database](../../part-database.md), take the current of every output and port at one level as `LOGIC-6` does, and add them up: all pins high for the sourced total, all low for the sunk one. A load that two pins share counts once. The sum is the worst case, with everything on at the same time. The one of the two sums that exceeds its limit by the higher factor is reported. Without part data an LED has the highest usual voltage of its colour, so the current is a low estimate. A resistor straight to a rail counts only for a pin that surely drives. The limit of a single supply pin or port is not judged, and loads whose resistance is not known (relay coils, buzzers, motors) are not counted.

**Fix.** Sink instead of source where the limit is asymmetric, drive LEDs through transistors or an LED driver, lower the currents, or spread loads over banks.

**References.** DS13560 table 22 (STM32G0B1); AN4899 §5.1.4.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LOGIC-4` reports on it.

### `logic-4_total_current`

<div class="berc-sheet" markdown>
![The test schematic logic-4_total_current](../../assets/schematics/logic-4_total_current.svg#only-light){ width="4336" }
![The test schematic logic-4_total_current](../../assets/schematics/logic-4_total_current-dark.svg#only-dark){ width="4336" }
</div>

```text
  warning    LOGIC-4 #83c   with 8 of its pins high at once, U1 would source 107.317 mA through D1, D2, D3, D4, D5, D6, D7, D8, R1, R2, R3, R4, R5, R6, R7 and R8 to GND, above the 80 mA that all its pins may source together (estimate)
                            part U1
                            related: net +3V3, net GND, part D1, part D2, part D3, part D4, part D5, part D6, part D7, part D8, part R1, part R2, part R3, part R4, part R5, part R6, part R7, part R8, pin U1.11, pin U1.12, pin U1.13, pin U1.14, pin U1.15, pin U1.16, pin U1.17, pin U1.18
                            U1 io_source_total = 80 mA (DS13560 table 22 p. 67) (partdb builtin:st/stm32g0b1.toml STM32G0B1)
                            +3V3 voltage = 3.3 V (sch logic-4_total_current.kicad_sch)
                            D1 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D2 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D3 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D4 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D5 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D6 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D7 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            D8 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), LOGIC-6 default)
                            fix: larger series resistors, a driver or transistors for the loads, or firmware that never turns them all on at once, with the finding waived for that reason
                            input in1:bdff6a6237fe4d74
```

<!-- berc:generated-end -->

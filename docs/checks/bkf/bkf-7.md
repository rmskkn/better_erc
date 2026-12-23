# `BKF-7` Power through IO or I2C lines

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-8, NET-10 |

**Data it needs:** graph, part classes, rails, rail voltages, pin roles, power states.

<!-- berc:facts-end -->

**Looks at.** Signal pins tied to a rail, the supply of their part, and which rails can be off while others are on.

**What it catches.** A part on a rail that can be off with a signal pin (an enable, a strap, a hold or write-protect input) tied straight to a rail that stays on: the clamp diode of the pin supplies the part, with no resistor to limit the current. A pin behind a pull-up resistor is reported by `BKF-2`, an I2C line by `BKF-8` and `I2C-11`, and a supply pin that is not connected or that no source reaches by `RAIL-1`. The data pin of a 1-Wire part that can take its supply from the line is left out: current into that pin is how the part works.

**Why it matters.** A part powered through its clamps works, mostly: the bench test passes because the pull-ups deliver enough current at 25 °C. It fails when the bus is low for long (the part browns out mid-transfer), when it draws a burst of current, or at temperature.

**Example.** A SPI flash on a switched `+3V3_MEM` rail whose `HOLD` pin is tied to the always-on `+3V3`: with the memory switched off, its supply stays a diode drop below 3.3 V, the part may not reset, and it can come back in an undefined state when the rail returns.

**How to check.** Parts whose supply is off in a power state where a rail on one of their signal pins is on, unless the pin is fail-safe. Without part data a digital pin is assumed to have the clamp diode, and the finding is an estimate.

**Fix.** Tie the pin to the part's own supply, or keep that supply on with the other rail.

**References.** SLAA689 §3.1.2; SZZA036 §4.4.6 "Input Clamp Current, IIK"; catalogue `WIRE-2`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-7` reports on it.

### `bkf-7_fed_through_signals`

<div class="berc-sheet" markdown>
![The test schematic bkf-7_fed_through_signals](../../assets/schematics/bkf-7_fed_through_signals.svg#only-light){ width="2679" }
![The test schematic bkf-7_fed_through_signals](../../assets/schematics/bkf-7_fed_through_signals-dark.svg#only-dark){ width="2679" }
</div>

```text
  warning    BKF-7 #7xh     U5 on +3V3_SENS, which is off when U2.3 (PA0) switches off U3.3 (EN): +3V3 still feeds +3V3_SENS through the clamp diodes of U5.4 (~{HOLD}), tied to it with no resistor in the way (estimate)
                            net +3V3_SENS, part U5
                            related: net +3V3, part U2, part U3, pin U2.3, pin U3.3, pin U5.4
                            +3V3_SENS off while +3V3 is on = +3V3_SENS off (derived power state `+3V3_SENS off`)
                            U5.4 supply = +3V3_SENS (derived the part's only supply)
                            U5.4 without supply = clamps to its supply (assumed a CMOS pin has a clamp diode to its supply)
                            fix: tie enables, straps and other fixed inputs to the part's own supply, or keep that supply on
                            input in1:3f11a4cc64f31ece
```

BKF-7 also fires on the test schematics of other checks: `rail-15_enable_levels`, `seq-2_enable_loops`.

<!-- berc:generated-end -->

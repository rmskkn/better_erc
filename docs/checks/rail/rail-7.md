# `RAIL-7` Feedback divider impedance outside the datasheet range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, RPT-6 |

**Data it needs:** graph, part classes, values, rails, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The divider at each regulator's feedback pin, and the reference, the feedback pin's current and the recommended resistors in the [part data](../../part-database.md). The resistor across the reference is the one to ground; for a regulator that makes a negative voltage it is the one to its own ground pin.

**What it catches.** A divider whose current is less than `bias_factor_min` times the current of the feedback pin, which then moves the output voltage. Also a resistor below or above the range the datasheet recommends: too high and the node picks up noise, too low and the divider wastes current.

**What it leaves out.** A regulator whose part data gives neither a feedback current nor a resistor range, and a feedback pin without a plain divider: a fixed output, or a network with other parts in it.

**Why it matters.** A 1 MΩ / 220 kΩ divider is tempting on a low-Iq design: the FB pin's bias current flows through the bottom resistor and moves Vout, and a high-impedance node next to the switch node picks up noise. A 1 kΩ divider on a 3.3 V rail burns 3 mA, more than the whole sleeping board.

**Example.** A TPS61099 (VREF 1.0 V, FB leakage up to 50 nA) set to 3.3 V with 4.7 MΩ over 2 MΩ to save microamps: 0.5 µA through the divider, only 10 times the leakage, which flows through the top resistor and can move the output by 50 nA × 4.7 MΩ = 0.24 V. The datasheet's own example uses 1 MΩ over 249 kΩ.

**How to check.** Divide the reference voltage by the resistor to ground and compare the result with 100 times the feedback pin's current. Then compare both resistors with the range in the datasheet.

**Fix.** Keep the divider current at least 100 times the feedback current. Use the resistors the datasheet recommends, and add the feed-forward capacitor it suggests if the top resistor is large.

**References.** SLVA477 §5 (Equation 9: divider current ≥ 100 × IFB); TPS61099 §8.2.2.2 (R2 current 100 times the FB leakage), §6.5 (IFB_LKG); AP64060 "Setting the Output Voltage" (too high values make the output susceptible to noise).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-7"]`, or for one run with `--set RAIL-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-7.bias_factor_min` | 100 | how many times the feedback pin's current the current through its divider is at least |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-7` reports on it.

### `rail-7_feedback_dividers`

<div class="berc-sheet" markdown>
![The test schematic rail-7_feedback_dividers](../../assets/schematics/rail-7_feedback_dividers.svg#only-light){ width="2747" }
![The test schematic rail-7_feedback_dividers](../../assets/schematics/rail-7_feedback_dividers-dark.svg#only-dark){ width="2747" }
</div>

```text
  warning    RAIL-7 #4tb    the feedback divider of U1 carries 600 nA, 6 times the 100 nA its pin FB takes: at least 100 times keeps the output voltage from moving
                            part R1, part R2, pin U1.4
                            related: part U1
                            U1 feedback current = 100 nA (datasheet DS5760-04 p. 10, 25 °C)
                            U1 reference = 600 mV (datasheet DS5760-04 p. 10)
                            least divider current = 10 µA (derived RAIL-7 default)
                            fix: the resistors the datasheet recommends, in the same ratio
                            input in1:135b6647eb200554
  warning    RAIL-7 #why    R4 between the feedback pin FB of U2 and its ground is 2 kΩ, below the 10 kΩ its datasheet recommends
                            part R4, pin U2.4
                            related: part U2
                            lowest resistance to its ground = 10 kΩ (datasheet SNVSAZ1A p. 12)
                            fix: the resistors the datasheet recommends, in the same ratio
                            input in1:737e9ceb4a0851e5
  warning    RAIL-7 #bb8    R5 between the feedback pin FB of U3 and the output is 4.99 kΩ, below the 10 kΩ its datasheet recommends
                            part R5, pin U3.4
                            related: part U3
                            lowest resistance to the output = 10 kΩ (datasheet SNVSB70F p. 21)
                            fix: the resistors the datasheet recommends, in the same ratio
                            input in1:be2ecb8606cea0c1
```

<!-- berc:generated-end -->

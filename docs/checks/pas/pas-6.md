# `PAS-6` Class 2 or 3 ceramic where the capacitance sets a frequency, time or corner that must hold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-7 |

**Missing:** LC and logic-gate RC oscillators, passive RC corners, integrators without a reset switch.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology. **Folds in:** [`CLK-2`](../clk/clk-2.md).

<!-- berc:facts-end -->

**Looks at.** The names of the timing and loop filter pins, the resistors and capacitors around op-amps, and the dielectric of each order code of the capacitors there.

**What it catches.** X5R, X7R, X6S, X7S, Y5V or Z5U capacitors that set a time or a frequency: RC timers and one-shots, RT/CT pins of oscillators and converters, VCO tank and PLL loop filter capacitors, active filter capacitors, integrators, LC oscillators. Crystal load capacitors are `CLK-2`'s.

**Why it matters.** Class 2 capacitance moves by percent where class 1 moves by ppm: ±15 % over temperature for X7R, a few percent per decade of hours of ageing (reset by every reflow), tens of percent lower at a DC bias, and lower again at small AC levels than at the 1 Vrms it is specified at. A timer computed for 1 s runs 0.7 s hot, a filter corner moves, a PLL loop loses phase margin.

**Example.** A converter's CT pin with a 1 nF X7R: the switching frequency drifts with temperature and differs board to board after reflow.

**How to check.** The check finds the capacitors that set something:

- from an `RT/CT` or `COSC` pin to ground, or from `CT` if the part has an `RT` pin too or is a switching converter
- at the threshold pin of a 555 and at the `REXT/CEXT` pin of a one-shot
- in a PLL loop filter with a resistor
- in an active filter: a net that one resistor or capacitor joins to an op-amp's input and another to its output, with a third one through which the signal comes in (Sallen-Key and multiple feedback). Without the third one it is the compensation of an error amplifier, whose corners need not hold

It reports a class 2 or 3 dielectric, one finding for each network. A capacitor that `PAS-1` reports against the datasheet's own words is left out.

A `CT` pin alone is the delay of a reset or the slope of a load switch, which need not hold, and is not judged. Neither is a capacitor that keeps an amplifier stable on a capacitive load (its resistor is below `filter_resistance`), a PLL supply pin with a bypass capacitor alone, a passive RC low-pass, or an integrator, which mostly compensates a control loop. An integrator that a switch resets is `PAS-10`'s. LC oscillators and RC oscillators of logic gates are not recognized.

The defaults of `filter_resistance` and `class1_largest` are chosen values: no source states them.

**Fix.** C0G/NP0 (available up to about 0.1 µF in small cases), PPS or PP film above that; or redesign for a larger resistor and a smaller capacitor.

**References.** ADI-CER (temperature and bias); MUR-VOLT (DC and AC level); MUR-AGE and KEM-X7R (ageing, 3 % per decade-hour, and de-ageing above the Curie point); KEM-C0G (±30 ppm/K, no ageing); MUR-GRM (EIA codes); ST-AN2867 for the crystal case.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-6"]`, or for one run with `--set PAS-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-6.filter_resistance` | 470 Ω | the least resistor of an active filter: a smaller one behind an op-amp's output only keeps the amplifier stable |
| `PAS-6.class1_largest` | 0.0000001 F | the largest value that C0G ceramics have in small cases: above it the fix names other ways out |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-6` reports on it.

### `pas-6_timing_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-6_timing_capacitors](../../assets/schematics/pas-6_timing_capacitors.svg#only-light){ width="2546" }
![The test schematic pas-6_timing_capacitors](../../assets/schematics/pas-6_timing_capacitors-dark.svg#only-dark){ width="2546" }
</div>

```text
  warning    PAS-6 #sah     C1 (X7R ceramic) sets the frequency of the oscillator at U1.3 (RT/CT): such a capacitance moves by percents with temperature, voltage and age
                            part C1
                            related: pin U1.3
                            C1 = X7R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            fix: C0G (NP0) capacitors of the same value
                            input in1:08c383b653993826
  warning    PAS-6 #bre     C9 and C10 (X7R ceramic) set the corner of the active filter around U7.1: such a capacitance moves by percents with temperature, voltage and age
                            part C9, part C10
                            related: pin U7.1
                            C9 = X7R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            C10 = X7R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            fix: C0G (NP0) capacitors of the same value
                            input in1:cfb06d618e4704de
  warning    PAS-6 #jfe     C3 (X5R ceramic) sets the time at U3.6 (THR): such a capacitance moves by percents with temperature, voltage and age
                            part C3
                            related: pin U3.6
                            C3 = X5R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            fix: a PPS or polypropylene film capacitor, or larger resistors with C0G capacitors of a smaller value
                            input in1:4845be53db138fe3
  warning    PAS-6 #epb     C6 and C7 (X7R ceramic) are in the PLL loop filter at U5.4 (CPOUT): such a capacitance moves by percents with temperature, voltage and age
                            part C6, part C7
                            related: pin U5.4
                            C6 = X7R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            C7 = X7R ceramic (sch pas-6_timing_capacitors.kicad_sch)
                            fix: C0G (NP0) capacitors of the same value
                            input in1:611d6ac05252b588
```

<!-- berc:generated-end -->

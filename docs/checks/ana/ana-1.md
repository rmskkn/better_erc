# `ANA-1` ADC input from a high-impedance source without a buffer

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12, RPT-6 |

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The dividers on the pins of an MCU that its ADC can read (pin functions), the resistance the pin sees through them, the capacitors to ground on the way, and the highest source resistance in the part data.

**What it catches.** An ADC input of an MCU whose source impedance (the Thevenin resistance of the divider in front of it, with a series resistor behind it) is above what the ADC can settle in its sampling time, with no buffer and no reservoir capacitor at the pin.

**Why it matters.** A SAR ADC samples by connecting a small capacitor (a few pF) to the pin for a short time. The source has to recharge it through its own resistance; when that takes longer than the sampling window the conversion reads low, and the error depends on what the previous channel was. Input leakage into a large source resistance adds an offset on top. The error is silent: plausible numbers, a few percent off, worse at fast scan rates.

**Example.** A battery monitor with a 1 MΩ / 100 kΩ divider (chosen for a tiny standby current) straight into an STM32G0B1 ADC pin: the Thevenin resistance is 91 kΩ, while the datasheet allows at most 50 kΩ for 12 bits even at the longest sampling time of 160.5 cycles (DS13560 Table 64). A 10 kΩ / 1.62 kΩ divider (about 1.4 kΩ) with a 100 nF capacitor at the pin is fine.

**How to check.** Find the ADC-capable pins in use (pin functions, `NET-12`) on the tap of a divider or behind a series resistor from it. Compute the source resistance seen from the pin (`RPT-6`), and compare it with the part's highest source resistance at 12 bits (`adc_source_ohms` in the part data). The finding quotes where the figure comes from and its conditions. Where the limit differs between silicon revisions, the figure is the lowest one, so a finding on a board with another revision can be waived.

- A capacitor to ground at the pin of at least 1000 sampling capacitances (`reservoir_ratio`) exempts it. The same capacitor on the tap leaves only the series resistor to count. Without the sampling capacitance in the part data, any capacitor counts.
- An output on the net, such as an op-amp's, exempts it.
- A pin with an ADC function that the schematic does not choose gives an estimate, and a divider below a logic output is left out.

Pins of one part that see the same resistance are one finding. Two cases are not judged: a part without the figure, and a divider with a thermistor, whose resistance changes. A shorter sampling time or a higher resolution lowers the limit, so a source under it still has to be checked against the firmware's settings.

The default of `reservoir_ratio` is a chosen value, not a datasheet figure.

**Fix.** A follower in front of the ADC, a capacitor at the pin (≥ 1000 × the sampling capacitance, and accept the slower signal), lower divider values, or a longer sampling time where the part allows it.

**References.** AN2834 §3.2.7 (effect of the analog signal source resistance), §4.2.7 (external analog buffer usage), §4.4 (high impedance source measurement); DS13560 Table 64 (maximum ADC RAIN); AoE3 chapter 13.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-1"]`, or for one run with `--set ANA-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-1.reservoir_ratio` | 1000 | the least capacitance at the pin that serves as a reservoir, in sampling capacitances of the ADC |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-1` reports on it.

### `ana-1_adc_source_resistance`

<div class="berc-sheet" markdown>
![The test schematic ana-1_adc_source_resistance](../../assets/schematics/ana-1_adc_source_resistance.svg#only-light){ width="2612" }
![The test schematic ana-1_adc_source_resistance](../../assets/schematics/ana-1_adc_source_resistance-dark.svg#only-dark){ width="2612" }
</div>

```text
  warning    ANA-1 #bec     U1.11 (PA0) and U1.15 (PA4) each see 90.909 kΩ through R1, R2, R3 and R4, above the 50 kΩ that the datasheet allows for the ADC at 12 bits (estimate)
                            net /BATTERY, net /BATTERY_22P, part U1
                            related: part R1, part R2, part R3, part R4, pin U1.11, pin U1.15
                            U1 highest source resistance = 50 kΩ (DS13564 table 64 p. 103, 12 bits, 160.5 cycles at 35 MHz) (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            U1.11 (PA0) and U1.15 (PA4) use = analog input (assumed a divider on a pin with an ADC input is read by the ADC)
                            fix: a capacitor to ground at the pin, an op-amp follower, or lower resistor values
                            input in1:ec32a5605798b8ae
  warning    ANA-1 #67y     U1.18 (PA7) sees 105 kΩ through R16, R17 and R18, above the 50 kΩ that the datasheet allows for the ADC at 12 bits (estimate)
                            net /SERIES_PIN, part U1
                            related: part R16, part R17, part R18, pin U1.18
                            U1 highest source resistance = 50 kΩ (DS13564 table 64 p. 103, 12 bits, 160.5 cycles at 35 MHz) (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            U1.18 (PA7) use = analog input (assumed a divider on a pin with an ADC input is read by the ADC)
                            fix: a capacitor to ground at the pin, an op-amp follower, or lower resistor values
                            input in1:7b7cee6b5b271b1d
```

<!-- berc:generated-end -->

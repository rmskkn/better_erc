# `LVL-8` Signal not referenced to GND

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7 |

**Missing:** gate drivers that refer to a switching node; grounds of unknown voltage.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The ICs whose ground pins all sit on one rail with a known voltage of at least `ground_offset_min` (0.5 V) against the board's ground. For each logic signal between such an IC and a part with another ground, it takes the levels from the outputs, transistors, switches and resistors on the line, and compares them with the thresholds and limits of the input, counted from the input's own ground.

**What it catches.** An input that never reads low, because the low level stays above its threshold. An input that is pulled more than `below_ground_max` (0.3 V) below its own ground through less than `clamp_resistor` (10 kΩ). An input on the shifted ground that goes above its absolute maximum. A usual case is an inverting buck-boost: a buck regulator whose ground pin sits on the negative output.

**What it leaves out.** A ground without a known voltage: an isolated ground (`GND-4`) and a gate driver that refers to a switching node. A line with a diode, a pass gate or a driver of unknown level is not judged.

**Why it matters.** A logic level is a voltage against the receiver's own ground. A buck IC used as an inverting buck-boost has its GND pin at −Vout, so an EN driven by a 3.3 V MCU against board ground arrives as 3.3 V + |Vout| at the IC: it may exceed EN's absolute maximum, and "low" (0 V) is still |Vout| above the IC's ground, above its VIH, so the converter can never be turned off.

**Example.** A buck regulator wired as an inverting buck-boost to make −5 V: its GND pin on `-5V`, EN from an MCU GPIO. With the GPIO low, EN sees +5 V against the IC's ground and the rail stays on; with it high, EN sees 8.3 V.

**How to check.** For each part whose ground pin is not on the board's ground, subtract the voltage of its ground from the levels at each input. Compare the results with the input's thresholds and absolute maximum. Do the same the other way round for its outputs, such as power-good. The allowed 0.3 V below ground, the 0.5 V between the grounds and the 10 kΩ of `clamp_resistor` are chosen values.

**Fix.** A level shift referenced to the IC's ground (a PNP or a small FET pair, an optocoupler), or a part with an enable referenced to board ground.

**References.** The regulator's datasheet section on inverting operation; AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-8"]`, or for one run with `--set LVL-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-8.ground_offset_min` | 0.5 V | the least voltage between a part's ground pins and the board's ground that counts as another reference |
| `LVL-8.low_level_max` | 0.8 V | the highest level that an input without a known threshold reads as low |
| `LVL-8.below_ground_max` | 0.3 V | how far below its own ground an input may be driven |
| `LVL-8.clamp_resistor` | 10000 ohm | the series resistance from which an input's clamp diode makes a level below its ground harmless |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-8` reports on it.

### `lvl-8_shifted_ground`

<div class="berc-sheet" markdown>
![The test schematic lvl-8_shifted_ground](../../assets/schematics/lvl-8_shifted_ground.svg#only-light){ width="2623" }
![The test schematic lvl-8_shifted_ground](../../assets/schematics/lvl-8_shifted_ground-dark.svg#only-dark){ width="2623" }
</div>

```text
  error      LVL-8 #3vc     the ground of U1 is -5V: U1.3 (EN) gets no less than 5 V against its ground -5V from U7.3 (PA0), above the high threshold of 1.38 V, so it never reads low
                            net /EN1, part U1
                            related: net -5V, part U7, pin U1.3, pin U7.3
                            -5V voltage = -5 V (derived voltage from the net name)
                            U1.3 high threshold = 1.38 V (partdb builtin:ti/lv14360.toml LV14360)
                            fix: a level shift that refers to the part's own ground (a transistor pair, an optocoupler), or a part whose control pins refer to the board's ground
                            input in1:561ad6fadc5637b5
  error      LVL-8 #q56     the ground of U2 is -5V: U2.3 (EN) gets no less than 5 V against its ground -5V from Q1, above the high threshold of 1.38 V, so it never reads low
                            net /EN2, part U2
                            related: net -5V, part Q1, pin U2.3
                            -5V voltage = -5 V (derived voltage from the net name)
                            U2.3 high threshold = 1.38 V (partdb builtin:ti/lv14360.toml LV14360)
                            fix: a level shift that refers to the part's own ground (a transistor pair, an optocoupler), or a part whose control pins refer to the board's ground
                            input in1:d301e10b154de8d0
  error      LVL-8 #m27     the ground of U4 is -5V: U7.4 (PA1) is pulled 5 V below its ground GND by U4.6 (PG)
                            net /PG4, part U4
                            related: net -5V, net GND, pin U4.6, pin U7.4
                            -5V voltage = -5 V (derived voltage from the net name)
                            fix: a level shift that refers to the part's own ground (a transistor pair, an optocoupler), or a part whose control pins refer to the board's ground
                            input in1:0c74252f48dd2732
```

<!-- berc:generated-end -->

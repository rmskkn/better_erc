# `RATE-23` Optocoupler LED current vs its CTR at the load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7, CFG-5 |

**Missing:** CTR over ageing, temperature and low LED current; an output pulled up inside an IC.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Each channel of an optocoupler, photorelay or photo-MOS in the [part database](../../part-database.md), with its LED driven through resistors by an IC pin or from rails of known voltage. The best case for the LED, with the highest supply and the lowest forward voltage, gives the most current it can get. That current is compared with the datasheet's `led_trigger_current`. For a phototransistor, it is multiplied by the lowest `ctr` and compared with the current that the output's pull resistor needs to leave no more than `low_level` of the supply across the transistor. An LED fed from the rails is also compared with its maximum forward current, at the typical forward voltage. The check is quiet when a connector or more than one pin can drive the LED, and when the output's pull resistor is not on the board.

**What it catches.** An optocoupler whose LED current is too low for its output to pull the load hard enough (output current = LED current × CTR, at the CTR's minimum), or too high for the LED's maximum forward current.

**Why it matters.** The current transfer ratio of phototransistor optocouplers varies widely from part to part (binned ranges spanning several times) and falls with LED ageing and temperature. A design that works with a typical-CTR part on the bench fails with a low-bin part, or after years of operation. Driving the LED harder ages it faster; driving it from a GPIO limits the current.

**Example.** A phototransistor optocoupler driven from a 3.3 V GPIO through 1 kΩ (LED forward voltage about 1.2 V): about 2 mA. With a minimum CTR of 50 % the output sinks only 1 mA, so a 1 kΩ pull-up to 5 V on the output (5 mA needed to pull it fully low) does not give a valid low. Photo-MOS relays such as the ISOM8600 have a trigger current instead of a CTR: the same calculation against the datasheet's maximum trigger current.

**How to check.** Compute the LED current from the drive voltage, the forward voltage and the series resistor. Compute the output current from the pull-up and the supply on the output side. Compare the two with the minimum CTR or the trigger current from the datasheet, and the LED current with its maximum. The check uses the CTR as the datasheet gives it, at its test current and 25 °C, so leave a margin for ageing, for temperature and for a lower LED current.

`low_level` (0.3 of the supply) is a chosen value, the usual input low level of CMOS logic.

**Fix.** More LED current within its rating, a larger output pull-up, a part with a higher CTR bin, or a digital isolator where speed and lifetime matter.

**References.** Wikipedia, Opto-isolator (current transfer ratio by type) ([en.wikipedia.org/wiki/Opto-isolator](https://en.wikipedia.org/wiki/Opto-isolator)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-23"]`, or for one run with `--set RATE-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-23.low_level` | 0.3 | the share of the supply that a phototransistor's output has to leave across it at most to switch |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-23` reports on it.

### `rate-23_optocoupler_drive`

<div class="berc-sheet" markdown>
![The test schematic rate-23_optocoupler_drive](../../assets/schematics/rate-23_optocoupler_drive.svg#only-light){ width="2780" }
![The test schematic rate-23_optocoupler_drive](../../assets/schematics/rate-23_optocoupler_drive-dark.svg#only-dark){ width="2780" }
</div>

```text
  warning    RATE-23 #0s5   the LED at U2.1 (VO617A) gets at most 2.3 mA from U1.3 (PA0) through R1, which at its lowest CTR of 50 % passes 1.15 mA, but R2 at its output needs 3.5 mA (estimate)
                            part U2, pin U2.1
                            related: net +3V3, net +5V, part R1, part R2, pin U1.3
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U2 forward voltage = 1.35 V (D83430 electrical characteristics p. 3, 60 mA) (partdb builtin:vishay/vo617a.toml VO617A)
                            lowest CTR = 50 % (D83430 current transfer ratio p. 4, IF = 5 mA, VCE = 5 V, 25 °C) (partdb builtin:vishay/vo617a.toml VO617A)
                            +5V voltage = 5 V (derived voltage from the net name)
                            RATE-23.low_level = 0.3 (assumed RATE-23.low_level)
                            fix: a larger pull resistor at the output, a smaller one at the LED, or a part of a higher CTR bin
                            input in1:00ee1a46536a3448
  warning    RATE-23 #6p1   the LED at U4.1 (VO1400AEFTR) gets at most 1.14 mA from U1.5 (PA2) through R5, below the 5 mA that turns every part on
                            part U4, pin U4.1
                            related: net +3V3, part R5, pin U1.5
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U4 forward voltage = 1.2 V (D84724 electrical characteristics p. 3, 5 mA) (partdb builtin:vishay/vo1400aef.toml VO1400AEF)
                            LED trigger current = 5 mA (D84724 electrical characteristics p. 3, 100 mA load, 25 °C) (partdb builtin:vishay/vo1400aef.toml VO1400AEF)
                            fix: a smaller series resistor within the LED's rating, or a transistor to drive it
                            input in1:fe45418c53b8c2a5
  warning    RATE-23 #tgk   the LED at U6.1 (VO617A) gets about 93.6 mA from +5V through R7, above its maximum forward current of 60 mA
                            part U6, pin U6.1
                            related: net +5V, part R7
                            +5V voltage = 5 V (derived voltage from the net name)
                            U6 forward voltage = 1.35 V (D83430 electrical characteristics p. 3, 60 mA) (partdb builtin:vishay/vo617a.toml VO617A)
                            maximum forward current = 60 mA (D83430 absolute maximum ratings p. 2) (partdb builtin:vishay/vo617a.toml VO617A)
                            fix: a larger series resistor
                            input in1:09b8eb304c6979cd
```

<!-- berc:generated-end -->

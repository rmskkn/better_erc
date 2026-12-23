# `LVL-2` 1V8 output to 3V3 input and similar: compare thresholds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, rail voltages, pin thresholds, signal following.

<!-- berc:facts-end -->

**Looks at.** The rail of each output and open-drain pull-up, the resistors on the line, and the high threshold and supply of each input it reaches.

**What it catches.** A push-pull output from a lower-voltage domain driving an input of a higher-voltage domain whose VIH is above the driver's VOH(min).

**Why it matters.** CMOS inputs typically switch at a fraction of their own supply: 0.7 · VDD for VIH on many parts, 2.31 V at 3.3 V. A 1.8 V output never gets there; the input sits in the undefined region, reads randomly, and draws shoot-through current (both input FETs half on). Some parts pass on the bench because their real threshold is near VDD/2, and fail on the next lot or at temperature.

**Example.** A 1.8 V SoC's UART TX into a 3.3 V USB-UART bridge whose RXD needs VIH = 2.0 V: characters drop at cold and on some boards only. A 3.3 V MCU into a 5 V 74HC input (VIH 3.5 V at 5 V) is the same mistake one level up; a 74HCT input (TTL thresholds, VIH 2.0 V) would accept it (SCEA035A §6).

**How to check.** For each line, take the rail of the output as its high level: the most it gives, without a load. Work out what reaches each input through the resistors of the line, so that a divider or a pull to another rail counts. Report the input when that level is below its high threshold. A line that only open-drain outputs drive, I²C included, stands at what its pull-ups give. An MCU pin that can work as an open drain is judged by the pull-up when that gives the higher level.

The threshold comes from the part data (`NET-7`). Without it, an input of a CMOS logic family is taken to need 0.7 · VDD, and any other input 0.7 · VDD or the TTL level of 2.0 V (`ttl_high`), whichever is lower; such a finding is an estimate. The check is quiet when a supply or its voltage is not known, and it does not follow a signal through a translator, a switch, a transistor or a diode. Two rails of the same nominal voltage are one level.

The lines between two parts on the same rails are one finding. A level that is too high for the input is `LVL-10`'s, and the lines between a transceiver and an MCU are `SER-17`'s.

**Fix.** A translator (LVC1T45 class for one direction), a receiver with TTL-compatible or fixed thresholds (74HCT, 74LVC at the higher supply with 5 V tolerant inputs driven from 3.3 V), or move the signal to a bank at the right voltage (`LVL-6`).

**References.** SCEA035A §2 and §6; Wikipedia, Logic level; AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-2"]`, or for one run with `--set LVL-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-2.ttl_high` | 2 V | the high threshold of an input with TTL levels: the most a part without data is taken to need, unless it is of a CMOS logic family |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-2` reports on it.

### `lvl-2_low_output_levels`

<div class="berc-sheet" markdown>
![The test schematic lvl-2_low_output_levels](../../assets/schematics/lvl-2_low_output_levels.svg#only-light){ width="2963" }
![The test schematic lvl-2_low_output_levels](../../assets/schematics/lvl-2_low_output_levels-dark.svg#only-dark){ width="2963" }
</div>

```text
  error      LVL-2 #aam     U7 on +3V3 gives U8.14 (SER) at most 1.65 V, below the 2.31 V that reads as high
                            net /HALVED, part U7, part U8
                            related: net +3V3, pin U8.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U7.4 supply = +3V3 (derived the part's only supply)
                            U8.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U8.14 high threshold = 2.31 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a receiver with TTL thresholds, or both parts on one I/O voltage
                            input in1:b0e2808a8b096858
  error      LVL-2 #h7c     U1 on +1V8 gives U2.14 (SER) at most 1.8 V, below the 2.31 V that reads as high
                            net /LOW_DATA, part U1, part U2
                            related: net +1V8, net +3V3, pin U2.14
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U1.4 supply = +1V8 (derived the part's only supply)
                            U2.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U2.14 high threshold = 2.31 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a receiver with TTL thresholds, or both parts on one I/O voltage
                            input in1:33c7ec6626bbf078
  error      LVL-2 #xpm     the pull-up to +1V8 gives U12.14 (SER) at most 1.8 V, below the 2.31 V that reads as high
                            net /OD_LOW, part U12
                            related: net +1V8, net +3V3, pin U12.14
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U12.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U12.14 high threshold = 2.31 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a receiver with TTL thresholds, or both parts on one I/O voltage
                            input in1:0b9904d80f806ae9
  error      LVL-2 #8v9     U3 on +3V3 gives U4.14 (SER) at most 3.3 V, below the 3.5 V that reads as high
                            net /SERIES_IN, part U3, part U4
                            related: net +3V3, net +5V, pin U4.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U3.4 supply = +3V3 (derived the part's only supply)
                            U4.14 supply = +5V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U4.14 high threshold = 3.5 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a receiver with TTL thresholds, or both parts on one I/O voltage
                            input in1:b1750fa9ac48a67d
```

LVL-2 also fires on the test schematics of other checks: `ana-1_adc_source_resistance`, `bkf-12_pull_ups_to_switched_rail`, `boot-2_shared_straps`, `boot-9_loaded_straps`, `lvl-7_several_rails`, `short-5_fixture_short`.

<!-- berc:generated-end -->

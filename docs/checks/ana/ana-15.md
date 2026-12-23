# `ANA-15` Sense gain times shunt drop saturates or wastes the range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on RPT-11, CFG-2 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin functions, signal following, part data, project file: nets.current.

<!-- berc:facts-end -->

**Looks at.** The shunt between the inputs of a current-sense amplifier, the amplifier's gain and output headroom from the part data, its supply and reference pins, the current that the project file states for a net of the shunt (`current` under `[nets]`), and the reference of the ADC that reads the output.

**What it catches.** An output that reaches the end of its range below the stated current, or one that uses less than a quarter of the ADC's range at that current.

**Why it matters.** Clipping loses exactly the overload currents a protection function needs. The opposite case looks harmless but costs resolution and makes the amplifier's offset a large share of every reading: a 0.5 V swing on a 3.3 V ADC throws away nearly three bits.

**Example.** A 5 mΩ shunt with an INA181A2 (gain 50) gives 0.25 V/A. Centred on REF = 1.65 V, the output covers about ±6.6 A; for a ±5.5 A range that is about 20 % headroom, one LSB about 3.2 mA. Swap in the A4 (gain 200) by BOM mistake and the output clips at ±1.65 A.

**How to check.** Multiply the stated current, the shunt and the gain. Compare the result with the room between the output at no current and the lower of two limits: the supply less the output's headroom, and the ADC's reference. With a reference pin above ground, the wider side counts, because the direction of the current is not stated. State the current on the net behind the shunt when the net in front of it also feeds other loads. Several amplifiers on one shunt are reported only when all of them have the same fault, since two gains on one shunt are usually two ranges. An output that a divider scales on its way to the ADC is checked for clipping only.

The defaults of `min_range_use`, `max_shunt`, and `max_filter` are chosen values, not datasheet figures.

**Fix.** Pick shunt and gain variant together so the full current lands at 70-90 % of the output range; move REF for asymmetric bidirectional currents.

**References.** INA181 §8.1.2 (RSENSE and device gain selection, Equations 2-4), §7.4.4 (input differential overload); AN2834 §3.2.6.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-15"]`, or for one run with `--set ANA-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-15.min_range_use` | 0.25 | the least share of the ADC's range the rated current should use |
| `ANA-15.max_shunt` | 1 ohm | a resistor below this between the sense inputs is a shunt |
| `ANA-15.max_filter` | 1000 ohm | the most resistance of a filter between the shunt and a sense input, or in a supply |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-15` reports on it.

### `ana-15_shunt_range`

<div class="berc-sheet" markdown>
![The test schematic ana-15_shunt_range](../../assets/schematics/ana-15_shunt_range.svg#only-light){ width="2524" }
![The test schematic ana-15_shunt_range](../../assets/schematics/ana-15_shunt_range-dark.svg#only-dark){ width="2524" }
</div>

```text
  warning    ANA-15 #bfw    U1 with a gain of 100 gives 5 V at the 1 A of /LOAD1 through R1 (50 mΩ), and +3V3 leaves room for 3.27 V: the reading stops at 654 mA
                            part R1, part U1
                            related: net +3V3, net /LOAD1, pin U8.11
                            /LOAD1 current = 1 A (project ana-15_shunt_range.berc.toml nets."/LOAD1".current)
                            U1 gain = 100 (datasheet SBOS793H table 6.5 p. 8)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a gain below 65 or a shunt below 32.7 mΩ
                            input in1:b91af64e053cd9aa
  warning    ANA-15 #415    U2 with a gain of 20 gives 20 mV at the 100 mA of /LOAD2 through R2 (10 mΩ), 1 % of the 3.27 V its ADC input can read: most of the resolution is lost
                            part R2, part U2
                            related: net +3V3, net /LOAD2, pin U8.12
                            /LOAD2 current = 100 mA (project ana-15_shunt_range.berc.toml nets."/LOAD2".current)
                            U2 gain = 20 (datasheet SBOS793H table 6.5 p. 8)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a higher gain, up to 3270 with this shunt, or a larger shunt
                            input in1:da7008b077d3ac3f
```

<!-- berc:generated-end -->

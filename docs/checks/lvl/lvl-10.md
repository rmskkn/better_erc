# `LVL-10` Higher-voltage output into a lower-voltage input above its absolute maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, rail voltages, pin roles, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The rail of each output and open-drain pull-up, the resistors and clamp diodes on the line, and the absolute maximum of each input in the part data.

**What it catches.** An output on a higher rail driving an input whose absolute maximum is its own VDD + 0.3 V (or similar): 5 V into a 3.3 V pin that is not 5 V tolerant, 3.3 V into a 1.8 V pin.

**Why it matters.** The input clamp diode conducts; the driver's output current flows into the lower rail and the pin, which is damage in the long run and back-powering in the short run (the lower domain stays half alive when it should be off). "5 V tolerant" is not a property of the whole MCU: on STM32 it holds only for FT pins, only in input mode, only with VDD present (below 3.6 V otherwise) and only with no analog function enabled (AN4899 §5.2.2, §6.3).

**Example.** A "1V8" rail `+1V8` is made by a TLV70233, a fixed 3.3 V LDO, so every translator and IO option on that rail puts about 3.2 V on a device that expects 1.8 V, until the regulator is swapped. A check that trusts the net name passes it.

**How to check.** Take the real voltage of each rail from its source (the regulator's part or feedback divider, not the net name; `NET-5`). Work out the level at each input as for `LVL-2`, and compare it with the absolute maximum of the pin (`NET-7`). An input that takes 5 V is known only by its part data. Without the figure the check is quiet on the pin.

A resistor in series with an output excuses the level in two cases:

- The limit is relative to the supply, so the input has a clamp diode of its own, and the resistor keeps its current to 1 mA (`own_clamp_current`).
- A diode to a rail or a Zener diode holds the line, with at least 100 Ω between the output and it (`clamp_resistor`). More resistance may follow. A Zener diode that is known to break down only above the limit does not count.

The 1 mA and 100 Ω are chosen values.

A pull-up to the higher rail is no such resistor: its current flows into the lower rail all the time the line is high.

The lines between two parts on the same rails are one finding. A level that is too low for the input is `LVL-2`'s, and the lines between a transceiver and an MCU are `SER-17`'s. An analog input is `ANA-13`'s and `ANA-20`'s.

**Fix.** A translator or a series resistor plus clamp sized for the injected current; or move to a tolerant pin (`MUX-8`); or fix the rail.

**References.** AN4899 §5.2.2, §6.3; SCEA035A §5 (overvoltage-tolerant inputs).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-10"]`, or for one run with `--set LVL-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-10.own_clamp_current` | 0.001 A | the current through a series resistor or divider that an input's own clamp diode takes without a finding |
| `LVL-10.clamp_resistor` | 100 ohm | the least series resistance in front of a clamp diode on the board |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-10` reports on it.

### `lvl-10_high_output_levels`

<div class="berc-sheet" markdown>
![The test schematic lvl-10_high_output_levels](../../assets/schematics/lvl-10_high_output_levels.svg#only-light){ width="2980" }
![The test schematic lvl-10_high_output_levels](../../assets/schematics/lvl-10_high_output_levels-dark.svg#only-dark){ width="2980" }
</div>

```text
  error      LVL-10 #7r5    U9 on +5V puts 5 V on U10.14 (SER), above the absolute maximum of 3.8 V
                            net /DAMPED_IN, part U9, part U10
                            related: net +3V3, net +5V, pin U10.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U9.4 supply = +5V (derived the part's only supply)
                            U10.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U10.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:003cdc3e591fea85
  error      LVL-10 #nm4    U1 on +5V puts 5 V on U2.14 (SER), above the absolute maximum of 3.8 V
                            net /DIRECT, part U1, part U2
                            related: net +3V3, net +5V, pin U2.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U1.4 supply = +5V (derived the part's only supply)
                            U2.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U2.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:003cdc3e591fea85
  error      LVL-10 #vaf    U15 on +3V3 puts 3.3 V on U16.14 (SER), above the absolute maximum of 2.3 V
                            net /LOWEST, part U15, part U16
                            related: net +1V8, net +3V3, pin U16.14
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            U15.4 supply = +3V3 (derived the part's only supply)
                            U16.14 supply = +1V8 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U16.14 absolute maximum = 2.3 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:a6f486ff59167a73
  error      LVL-10 #996    U25 on +5V puts 5 V on U26.14 (SER), above the absolute maximum of 3.8 V
                            net /LO_3, part U25, part U26
                            related: net +3V3, net +5V, pin U26.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U25.4 supply = +5V (derived the part's only supply)
                            U26.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U26.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:003cdc3e591fea85
  error      LVL-10 #8kr    the pull-up to +5V puts 5 V on U12.14 (SER), above the absolute maximum of 3.8 V
                            net /OD_HIGH, part U12
                            related: net +3V3, net +5V, pin U12.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U12.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U12.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:003cdc3e591fea85
  error      LVL-10 #5yg    U23 on +5V puts 5 V on U24.14 (SER), above the absolute maximum of 3.8 V
                            net /ZH_2, part U23, part U24
                            related: net +3V3, net +5V, pin U24.14
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            +5V voltage = 5 V (derived voltage from the net name)
                            U23.4 supply = +5V (derived the part's only supply)
                            U24.14 supply = +3V3 (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            U24.14 absolute maximum = 3.8 V (partdb builtin:ti/sn74ac595.toml SN74AC595)
                            fix: a level translator, a divider, an input that takes the voltage, or both parts on one I/O voltage
                            input in1:003cdc3e591fea85
```

LVL-10 also fires on the test schematics of other checks: `hs-13_source_side`, `lvl-1_foreign_pull_ups`, `rail-15_enable_levels`.

<!-- berc:generated-end -->

# `RAIL-22` Inductor value outside the datasheet range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, RPT-3 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The inductor at the switching node of each step-down or buck-boost converter, and the recommended inductance and ripple current in the [part data](../../part-database.md). The value is the inductor's Value field, or the inductance of its MPN in the parts snapshot. For a step-down converter the ripple current is computed at the highest input, from the input and output voltages and the switching frequency.

**What it catches.** An inductor outside the range the datasheet gives, or one whose ripple current is far from the share of the rated current the datasheet recommends. A computed inductance has a margin of `value_factor_max`. A part with both a stated range and a recommended ripple current is judged by the wider of the two.

**What it leaves out.** The saturation current, which [`RATE-15`](../rate/rate-15.md) compares with the peak. An inductor without a readable value, a converter without these figures in its part data, and boost and flyback converters are not judged.

**Why it matters.** Too small: the ripple current is large, the peak current reaches the switch limit before the rated load, and the output ripple grows. Too large: the response to a load step is slow, and a current-mode part whose slope compensation assumes a certain ripple may become unstable.

**Example.** An LM61460-Q1 at 400 kHz that makes 5 V from 12 V has 1.1 A of ripple with 6.8 µH, 18 % of its rated 6 A. With 1 µH the ripple is 7.3 A, more than the rated current itself. An AP64060 takes 4.7 µH to 33 µH, so a 2.2 µH inductor from a faster converter is too small for it.

**How to check.** Compute L = Vout · (Vin − Vout) / (Vin · ΔIL · fSW) at the highest input, with the ripple current ΔIL the datasheet recommends, usually 20 % to 40 % of the rated current. Compare it, and the range or table in the datasheet, with the fitted value. The margin of 1.5 (`value_factor_max`) is a chosen value.

**Fix.** The inductance the datasheet gives for this input, output and switching frequency.

**References.** SLVA477 §3 (inductor selection); SLVA372 §3; LM61460-Q1 (SNVSB70F) p. 32 and 33; AP64060 "Inductor" (Eq. 5).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-22"]`, or for one run with `--set RAIL-22.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-22.value_factor_max` | 1.5 | how many times smaller or larger than the inductance computed from the datasheet's ripple current the inductor may be |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-22` reports on it.

### `rail-22_inductor_values`

<div class="berc-sheet" markdown>
![The test schematic rail-22_inductor_values](../../assets/schematics/rail-22_inductor_values.svg#only-light){ width="2750" }
![The test schematic rail-22_inductor_values](../../assets/schematics/rail-22_inductor_values-dark.svg#only-dark){ width="2750" }
</div>

```text
  warning    RAIL-22 #2ek   L1 of U1 is 2.2 µH, below the least its datasheet gives here, 4.7 µH: the ripple current is high, and the current limit is reached below the rated load
                            part L1
                            related: part U1
                            L1 inductance = 2.2 µH (sch rail-22_inductor_values.kicad_sch)
                            U1 recommended inductance = 4.7 µH to 33 µH (datasheet DS44123 p. 13)
                            fix: the inductor value the datasheet gives for this input, output and switching frequency
                            input in1:ff42dc40a858d730
  warning    RAIL-22 #c79   L2 of U2 is 1 µH, below the least its datasheet gives here, 2.027 µH: the ripple current is high, and the current limit is reached below the rated load
                            part L2
                            related: net +5V_B, net +12V, part R32, part U2
                            L2 inductance = 1 µH (sch rail-22_inductor_values.kicad_sch)
                            +12V highest voltage = 12 V (derived voltage from the net name)
                            +5V_B voltage = 5.016 V (derived the reference of U2 (partdb builtin:ti/lm61460-q1.toml LM61460-Q1) through its divider R3, R4)
                            U2 switching frequency = 400 kHz (derived R32 of 33.2 kΩ, SNVSB70F table 8.5 p. 7, RT of 5.76 kΩ, 33.2 kΩ and 66.5 kΩ)
                            U2 rated current = 6 A (datasheet SNVSB70F table 8.3 p. 5)
                            U2 ripple current = 10 % to 40 % of the rated current (datasheet SNVSB70F p. 32 and 33)
                            margin of the computed inductance = 1.5 times (derived RAIL-22 default)
                            fix: the inductor value the datasheet gives for this input, output and switching frequency
                            input in1:cd435344d38b7862
  warning    RAIL-22 #f4m   L3 of U3 is 47 µH, above the most its datasheet gives here, 18.246 µH: the ripple current is too low for the control loop
                            part L3
                            related: net +5V_C, net +12V, part R33, part U3
                            L3 inductance = 47 µH (sch rail-22_inductor_values.kicad_sch)
                            +12V highest voltage = 12 V (derived voltage from the net name)
                            +5V_C voltage = 5.016 V (derived the reference of U3 (partdb builtin:ti/lm61460-q1.toml LM61460-Q1) through its divider R5, R6)
                            U3 switching frequency = 400 kHz (derived R33 of 33.2 kΩ, SNVSB70F table 8.5 p. 7, RT of 5.76 kΩ, 33.2 kΩ and 66.5 kΩ)
                            U3 rated current = 6 A (datasheet SNVSB70F table 8.3 p. 5)
                            U3 ripple current = 10 % to 40 % of the rated current (datasheet SNVSB70F p. 32 and 33)
                            margin of the computed inductance = 1.5 times (derived RAIL-22 default)
                            fix: the inductor value the datasheet gives for this input, output and switching frequency
                            input in1:3e6098db5b47f5ef
```

RAIL-22 also fires on the test schematics of other checks: `bom-16_precision_tolerance`, `name-3_unnamed_voltage`, `pas-31_core_loss`, `pas-9_singing_capacitors`, `pin-9_tvs_clamp`, `rail-25_low_input`, `rail-2_divider_output`.

<!-- berc:generated-end -->

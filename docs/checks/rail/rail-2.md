# `RAIL-2` Regulator output from its divider vs the net it feeds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, RPT-6 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, part data. **Folds in:** [`RAIL-3`](rail-3.md).

<!-- berc:facts-end -->

**Looks at.** The output of each regulator with a feedback divider, computed from the reference voltage in the [part data](../../part-database.md) and the resistors, against the voltage the project file states for the rail or, without one, the voltage in its name. Rails behind a ferrite, a fuse, a net tie, a filter inductor or a 0 Ω resistor are compared too.

**What it catches.** An adjustable DC-DC or LDO whose output, computed as Vout = VFB · (1 + Rtop / Rbottom), is further than `voltage_tolerance` (5 %) from the voltage of the rail, or outside the range the project file states. When the two resistors in each other's place give the right voltage, the finding says so.

**What it leaves out.** A regulator whose part data has no `vfb`, a divider with a branch that carries current (a trim from a DAC), and a rail that no name and no project file gives a voltage. A fixed-output regulator is `RAIL-3`'s. The sign is not compared (`NAME-11`).

**Why it matters.** A divider swapped top for bottom, a value from another design or a 1 % slip in a BOM line puts the wrong voltage on every part of the rail at the first power-up. Nothing in an ordinary ERC looks at values.

**Example.** An AP64060 (VFB 0.8 V) with 69.8 kΩ over 22.1 kΩ gives 0.8 × (1 + 69.8 / 22.1) = 3.33 V, right for a `+3V3` rail, and the datasheet's Table 1 gives the same pair for 3.3 V. An RT5760 (VFB 0.6 V) with 45.3 kΩ over 10 kΩ gives 3.32 V. Either pair with the resistors swapped gives 1.05 V (AP64060) or 0.73 V (RT5760).

**How to check.** Find the regulator's FB pin, follow it to the resistors to the output and to ground, compute Vout with VFB from the part data, and compare it with the rail's voltage. The tolerance of 5 % (`voltage_tolerance`) is a chosen value.

**Fix.** Recompute the divider from the datasheet equation; keep the bottom resistor at the datasheet's recommended value and solve for the top one.

**References.** SLVA477 §5 (output voltage setting); AP64060 "Setting the Output Voltage" (Eq. 4, Table 1); RT5760 pin description (FB, 0.6 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-2"]`, or for one run with `--set RAIL-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-2.voltage_tolerance` | 0.05 | how far the computed output may be from the voltage in the name or the project file, as a fraction of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-2` reports on it.

### `rail-2_divider_output`

<div class="berc-sheet" markdown>
![The test schematic rail-2_divider_output](../../assets/schematics/rail-2_divider_output.svg#only-light){ width="2117" }
![The test schematic rail-2_divider_output](../../assets/schematics/rail-2_divider_output-dark.svg#only-dark){ width="2117" }
</div>

```text
  error      RAIL-2 #3jr    +1V8 is named for 1.8 V and +1V8_A is named for 1.8 V but the divider R5 and R6 sets U3 to 3.318 V
                            net +1V8, net +1V8_A, part R5, part R6, part U3
                            U3 feedback reference = 600 mV (datasheet DS5760-04 p. 10)
                            R5 = 45.3 kΩ (sch rail-2_divider_output.kicad_sch)
                            R6 = 10 kΩ (sch rail-2_divider_output.kicad_sch)
                            U3 output = 3.318 V (derived the reference of U3 (partdb builtin:richtek/rt5760.toml RT5760) through its divider R5, R6)
                            +1V8 voltage by name = 1.8 V (derived voltage from the net name)
                            +1V8_A voltage by name = 1.8 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:1bb5b46acf26db51
  error      RAIL-2 #mf1    +3V3_A is named for 3.3 V but the divider R1 and R2 sets U1 to 732.45 mV
                            net +3V3_A, part R1, part R2, part U1
                            U1 feedback reference = 600 mV (datasheet DS5760-04 p. 10)
                            R1 = 10 kΩ (sch rail-2_divider_output.kicad_sch)
                            R2 = 45.3 kΩ (sch rail-2_divider_output.kicad_sch)
                            U1 output = 732.45 mV (derived the reference of U1 (partdb builtin:richtek/rt5760.toml RT5760) through its divider R1, R2)
                            +3V3_A voltage by name = 3.3 V (derived voltage from the net name)
                            fix: swap R1 and R2: the other way round they set 3.318 V
                            input in1:dba0ca5da1355895
  error      RAIL-2 #323    VCORE is stated as 1.2 V but the divider R7 and R8 sets U4 to 999 mV
                            net VCORE, part R7, part R8, part U4
                            U4 feedback reference = 600 mV (datasheet DS5760-04 p. 10)
                            R7 = 6.65 kΩ (sch rail-2_divider_output.kicad_sch)
                            R8 = 10 kΩ (sch rail-2_divider_output.kicad_sch)
                            U4 output = 999 mV (derived the reference of U4 (partdb builtin:richtek/rt5760.toml RT5760) through its divider R7, R8)
                            VCORE voltage = 1.2 V (project rail-2_divider_output.berc.toml nets.VCORE.voltage)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:faccd9a098d34b37
```

<!-- berc:generated-end -->

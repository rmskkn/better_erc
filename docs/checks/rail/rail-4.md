# `RAIL-4` Fixed-output regulator whose MPN voltage differs from the net it feeds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7 |

**Missing:** regulators with several outputs, rails fed by several converters.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, part data. **Folds in:** [`RAIL-3`](rail-3.md).

<!-- berc:facts-end -->

**Looks at.** The output voltage of each regulator with a fixed output, from the part database or its part number, against the voltage that the project file states for the rail it feeds. Rails behind a ferrite, inductor, fuse, net tie or 0 Ω resistor are compared as well. Without a stated voltage, the voltage in the net's name counts if only the part database knows the output.

**What it catches.** A regulator with a fixed output on a rail that is meant to have another voltage, where `RAIL-3` cannot see it: the net name carries no voltage (`VCORE`) and the project file states one, or the part number does not spell the output in a form that can be read without the datasheet. A difference up to `voltage_tolerance` (5 %) passes, and so does any output inside a range that the project file gives.

**What it leaves out.** A net name that disagrees with the voltage in the part number (`RAIL-3`), an adjustable regulator (`RAIL-2`), and a part whose fields name two different parts (`RAIL-23`). Chargers, load switches, parts with several outputs and rails that several converters feed are not judged.

**Why it matters.** The symbol is usually shared across the voltage options and the value field is copied from the BOM, so the sheet reads "1V8" next to a 3.3 V part and nothing looks wrong. Every part on the rail gets the wrong supply.

**Example.** The project file states 1.2 V for `VCORE`, and a TLV70233 (3.3 V) feeds it. Nothing on the sheet shows the error, because the name holds no voltage. The part for a 1.2 V rail is the TLV70212.

**How to check.** Take the output voltage from the datasheet's ordering table for the exact part number, and compare it with the voltage that the parts on the rail need. Do this for every part number that the BOM line allows, not only for the first. The tolerance of 5 % (`voltage_tolerance`) is a chosen value.

**Fix.** Order the right voltage option, and put the voltage in the symbol's value so the sheet shows it.

**References.** TLV702 §11.1.2 Device Nomenclature.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-4"]`, or for one run with `--set RAIL-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-4.voltage_tolerance` | 0.05 | how far the output may be from the voltage in the project file or the name, as a fraction of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-4` reports on it.

### `rail-4_fixed_output`

<div class="berc-sheet" markdown>
![The test schematic rail-4_fixed_output](../../assets/schematics/rail-4_fixed_output.svg#only-light){ width="2607" }
![The test schematic rail-4_fixed_output](../../assets/schematics/rail-4_fixed_output-dark.svg#only-dark){ width="2607" }
</div>

```text
  error      RAIL-4 #ekg    +1V8 is named for 1.8 V and +1V8_A is named for 1.8 V but U1 (NCP563SQ33T1G) makes 3.3 V
                            net +1V8, net +1V8_A, part U1
                            U1 output = 3.3 V (partdb builtin:onsemi/ncp563.toml NCP563)
                            +1V8 voltage by name = 1.8 V (derived voltage from the net name)
                            +1V8_A voltage by name = 1.8 V (derived voltage from the net name)
                            fix: the part number with the output that the rail is meant to have
                            input in1:8b8454b58c5f430b
  error      RAIL-4 #n25    VCORE is stated as 1.2 V but U2 (TLV70233) makes 3.3 V
                            net VCORE, part U2
                            U2 output = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            VCORE voltage = 1.2 V (project rail-4_fixed_output.berc.toml nets.VCORE.voltage)
                            fix: the part number with the output that the rail is meant to have
                            input in1:2cf44069f0d86188
```

<!-- berc:generated-end -->

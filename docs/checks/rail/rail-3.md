# `RAIL-3` Net name carries a voltage that is wrong

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, RPT-6 |

**Data it needs:** graph, part classes, values, rails, rail voltages.

<!-- berc:facts-end -->

**Looks at.** The voltage in a rail's name, against what makes the rail: the output a fixed regulator's MPN (without one, its Value) states, the stated voltage of a module's own regulator pin, or a resistor divider from a rail of known voltage when nothing else feeds the net. A rail behind a ferrite, inductor, fuse, net tie or 0 Ω resistor counts as the regulator's.

**What it catches.** A net whose name says one voltage (`+1V8_LDO`, `_3V3`, `5V0_`) while the source that feeds it makes another: a fixed regulator, a module's own regulator, a divider. A difference up to `voltage_tolerance` (5 % of the name's voltage) passes: `+1V25` at 1.2 V is a rounded name.

**What it leaves out.** An adjustable regulator: its reference voltage is not known yet, so its feedback divider gives no output voltage (`RAIL-2`). A regulator with several outputs, one whose ground pin sits on no ground, a charger, and a rail whose regulators state different voltages or none are not judged either. The sign is not compared (`NAME-11`), and a net the project file gives a range is `NAME-8`'s.

**Why it matters.** People and firmware trust the name. A rail named 1.8 V that is 3.3 V gets connected to 1.8 V parts in the next revision, and the test plan measures against the wrong value. When the name is right and the part is wrong, the same comparison finds the real bug (`RAIL-4`).

**Example.** A `+1V8` net is fed by a 3.3 V LDO that runs in dropout from a 3.32 V rail, so it sits at about 3.2 V. Firmware that trusts the name offers "1.8 V" IO levels that are really 3.2 V.

**How to check.** Parse the voltage from the name (`NET-5` already does), take the source's voltage from the regulator's part number or the divider's resistors, report a difference beyond the tolerance. The tolerance of 5 % (`voltage_tolerance`) is a chosen value.

**Fix.** Fix the part (usually) or rename the net; never both without deciding which was meant.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-3"]`, or for one run with `--set RAIL-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-3.voltage_tolerance` | 0.05 | how far the made voltage may be from the one in the name, as a fraction of the name's |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-3` reports on it.

### `rail-3_wrong_voltage_names`

<div class="berc-sheet" markdown>
![The test schematic rail-3_wrong_voltage_names](../../assets/schematics/rail-3_wrong_voltage_names.svg#only-light){ width="2176" }
![The test schematic rail-3_wrong_voltage_names](../../assets/schematics/rail-3_wrong_voltage_names-dark.svg#only-dark){ width="2176" }
</div>

```text
  warning    RAIL-3 #zz2    +1V25_REF is named for 1.25 V but the divider R3 and R4 from +5V makes 2.5 V
                            net +1V25_REF, part R3, part R4
                            related: net +5V
                            +5V voltage = 5 V (derived voltage from the net name)
                            divided voltage = 2.5 V (derived RAIL-3: top voltage × Rbottom / (Rtop + Rbottom))
                            +1V25_REF voltage by name = 1.25 V (derived voltage from the net name)
                            fix: resistors for the voltage in the name, or a net name with the voltage they make
                            input in1:17802b874fa0b23f
  warning    RAIL-3 #jn8    +1V8_A is named for 1.8 V and +1V8_LDO for 1.8 V but U1 (TLV70233) makes 3.3 V
                            net +1V8_A, net +1V8_LDO, part U1
                            U1 output = 3.3 V (sch rail-3_wrong_voltage_names.kicad_sch)
                            +1V8_A voltage by name = 1.8 V (derived voltage from the net name)
                            +1V8_LDO voltage by name = 1.8 V (derived voltage from the net name)
                            fix: the part for the voltage in the name, or a net name with the voltage the part makes
                            input in1:a82e04a2cd89d94d
  warning    RAIL-3 #8hz    +2V5 is named for 2.5 V but U3 (AMS1117-3.3) makes 3.3 V
                            net +2V5, part U3
                            U3 output = 3.3 V (sch rail-3_wrong_voltage_names.kicad_sch)
                            +2V5 voltage by name = 2.5 V (derived voltage from the net name)
                            fix: the part for the voltage in the name, or a net name with the voltage the part makes
                            input in1:b173d4120eae995c
  warning    RAIL-3 #n83    +3V3_BUCK is named for 3.3 V but U5 (LM2596S-5.0) makes 5 V
                            net +3V3_BUCK, part U5
                            U5 output = 5 V (sch rail-3_wrong_voltage_names.kicad_sch)
                            +3V3_BUCK voltage by name = 3.3 V (derived voltage from the net name)
                            fix: the part for the voltage in the name, or a net name with the voltage the part makes
                            input in1:c1f09968ed05a919
  warning    RAIL-3 #xqz    +3V3_M is named for 3.3 V but U9 (R-78E5.0-0.5) makes 5 V
                            net +3V3_M, part U9
                            U9 output = 5 V (sch rail-3_wrong_voltage_names.kicad_sch)
                            +3V3_M voltage by name = 3.3 V (derived voltage from the net name)
                            fix: the part for the voltage in the name, or a net name with the voltage the part makes
                            input in1:31fa666d89dea929
```

RAIL-3 also fires on the test schematics of other checks: `rail-2_divider_output`, `rail-4_fixed_output`, `rate-11_supply_range`.

<!-- berc:generated-end -->

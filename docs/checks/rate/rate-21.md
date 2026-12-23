# `RATE-21` Linear regulator dissipation vs its package

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on RPT-2, CFG-2, CFG-5 |

**Data it needs:** graph, part classes, rail voltages, pin roles, part data, project file: nets.current. **Folds in:** [`RATE-6`](rate-6.md).

<!-- berc:facts-end -->

**Looks at.** The highest input voltage and the output voltage of each linear regulator, the current that the project file states for its output rail, the ambient temperature, and the thermal resistance and highest junction temperature in the [part data](../../part-database.md).

**What it catches.** A linear regulator whose dissipation, (Vin − Vout) × Iout, raises its junction above the maximum temperature for its package: a SOT-23 at about 250 °C/W cannot dissipate 0.3 W in a warm box.

**Why it matters.** LDOs are chosen by current and dropout; the heat is forgotten. An LDO dropping 5 V to 1.8 V at 100 mA burns 0.32 W, and in a SOT-23 that is about 80 °C above ambient. The regulator goes into thermal shutdown and the rail cycles on and off, or the part runs at the edge of its rating for its whole life.

**Example.** An adjustable IO supply is an LDO from a 5 V VBUS, set to 1.8 V. With several outputs shorted at once through their series resistors it delivers about 90 mA and dissipates roughly 0.3 W: a TLV702 in SOT-23 (RθJA 249.2 °C/W) would rise about 75 °C, too much. A SOT-223 or a DFN with a thermal pad suits it better.

**How to check.** Multiply (Vin − Vout) by the output current and by the junction-to-ambient thermal resistance of the package (RθJA), and add the ambient temperature. The result must stay below the maximum junction temperature.

The project file has to state a current: `[nets."NAME"] current`. Without one the check does not run. The current is the `current` of a net on the output's rail, the largest one if several are stated. The ambient is the `max` of `[intent] ambient`. If the project file has none, the check takes 25 °C, a chosen value, and the finding is an estimate.

The check says nothing about a regulator whose thermal resistance is not in the part data, one with a second supply on its output rail, or a negative regulator. It leaves out the regulator's own supply current, which is small beside the load. RθJA holds for the board in the datasheet: more copper lowers it, less copper raises it.

**Fix.** A package with lower thermal resistance and copper under it, a lower input voltage (a buck first), or a switching regulator.

**References.** TLV702 datasheet §6.4 "Thermal Information" (RθJA 249.2 °C/W for SOT-23); AP2112 datasheet, absolute maximum ratings (RθJA of three packages); SLVA118 §3 (power dissipation), §4 (thermal equations); SPRA953 §1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-21"]`, or for one run with `--set RATE-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-21.ambient` | 25 °C | the ambient temperature when the project file states none |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-21` reports on it.

### `rate-21_regulator_heat`

<div class="berc-sheet" markdown>
![The test schematic rate-21_regulator_heat](../../assets/schematics/rate-21_regulator_heat.svg#only-light){ width="2800" }
![The test schematic rate-21_regulator_heat](../../assets/schematics/rate-21_regulator_heat-dark.svg#only-dark){ width="2800" }
</div>

```text
  warning    RATE-21 #ttj   U3 (AP2112R5-1.8TRG1) burns 960 mW between +5V (5 V) and +1V8_C (1.8 V) at the 300 mA of +1V8_C: at 60 °C ambient that puts its junction at about 175 °C, above the 150 °C it may reach
                            net +1V8_C, net +5V, part U3
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            +1V8_C voltage = 1.8 V (partdb builtin:diodes/ap2112.toml AP2112)
                            U3 thermal resistance = 120 °C/W (datasheet DS39724 absolute maximum ratings p. 3, SOT89-5, no heatsink)
                            U3 highest junction temperature = 150 °C (datasheet DS39724 absolute maximum ratings p. 3)
                            ambient = 60 °C (project rate-21_regulator_heat.berc.toml intent.ambient)
                            +1V8_C current = 300 mA (project rate-21_regulator_heat.berc.toml nets."+1V8_C".current)
                            fix: a package with a thermal pad and copper under it, a lower input voltage from a switching converter in front, or a switching regulator
                            input in1:c4a36a18228aee79
  warning    RATE-21 #0g7   U1 (AP2112K-3.3TRG1) burns 1.02 W between +5V (5 V) and +3V3_A (3.3 V) at the 600 mA of +3V3_A: at 60 °C ambient that puts its junction at about 248 °C, above the 150 °C it may reach
                            net +3V3_A, net +5V, part U1
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            +3V3_A voltage = 3.3 V (partdb builtin:diodes/ap2112.toml AP2112)
                            U1 thermal resistance = 184 °C/W (datasheet DS39724 absolute maximum ratings p. 3, SOT25, no heatsink)
                            U1 highest junction temperature = 150 °C (datasheet DS39724 absolute maximum ratings p. 3)
                            ambient = 60 °C (project rate-21_regulator_heat.berc.toml intent.ambient)
                            +3V3_A current = 600 mA (project rate-21_regulator_heat.berc.toml nets."+3V3_A".current)
                            fix: a package with a thermal pad and copper under it, a lower input voltage from a switching converter in front, or a switching regulator
                            input in1:ec7483b53597623c
  warning    RATE-21 #84b   U5 (AP2112K-3.3TRG1) burns 765 mW between +5V (5 V) and +3V3_E (3.3 V) at the 450 mA of +3V3_E: at 60 °C ambient that puts its junction at about 201 °C, above the 150 °C it may reach
                            net +3V3_E, net +5V, part U5
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            +3V3_E voltage = 3.3 V (partdb builtin:diodes/ap2112.toml AP2112)
                            U5 thermal resistance = 184 °C/W (datasheet DS39724 absolute maximum ratings p. 3, SOT25, no heatsink)
                            U5 highest junction temperature = 150 °C (datasheet DS39724 absolute maximum ratings p. 3)
                            ambient = 60 °C (project rate-21_regulator_heat.berc.toml intent.ambient)
                            +3V3_E current = 450 mA (project rate-21_regulator_heat.berc.toml nets."+3V3_E".current)
                            fix: a package with a thermal pad and copper under it, a lower input voltage from a switching converter in front, or a switching regulator
                            input in1:e10822ab22f397d4
```

RATE-21 also fires on the test schematics of other checks: `lay-25_hot_neighbours`, `rate-6_regulator_current`.

<!-- berc:generated-end -->

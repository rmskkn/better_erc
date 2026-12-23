# `ANA-7` Op-amp output swing vs what the next stage needs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, NET-10, RPT-10 |

**Missing:** ranges an ADC or comparator needs; swing at the actual load.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin thresholds, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Op-amp output swing (part data), the levels at the inputs, the feedback resistors, the thresholds of logic inputs on the output.

**What it catches.** An op-amp output expected to reach a level it cannot: 0 V on a single-supply part, or the positive rail, when its output stops tens or hundreds of mV short under the actual load.

**Why it matters.** "Rail-to-rail output" means within 10-50 mV at light load, more as the load current rises; older outputs stop 1-1.5 V short. A single-supply current or sensor amplifier then cannot show "zero": the low end of the range is lost, and a reading that should be 0 sits at 20 mV forever. Downstream comparators and ADCs inherit the dead zone.

**Example.** A unidirectional current monitor with REF at ground: the INA181's output swing to ground is specified at 5 mV, but with a +40 µV offset at gain 200 the output cannot go below 8 mV (its own datasheet example), so the first 40 µV of shunt voltage (4 mA on a 10 mΩ shunt) never shows. A TLV9004 follower on 5 V that drives a 13.7 kΩ / 26.7 kΩ divider swings to within about 20 mV of the rails at 10 kΩ, so 0 V and 5 V read as about 13 mV and 3.29 V at the ADC.

**How to check.** For a follower, an inverting or a non-inverting stage whose inputs have known levels (rails, dividers, nets with a `voltage` range in the project file), work out the output range and compare it with the output swing in the part data (`out_footroom`, `out_headroom`). Up to `shortfall` (25 mV) out of reach is accepted. For an output right on a logic input, compare the top of the swing with the input's high threshold. The range an ADC or a comparator needs is for the reviewer.

The defaults of `shortfall` and `ttl_high` are chosen values, not datasheet figures.

**Fix.** Offset the signal off the rail (REF slightly above ground, a mid-rail bias), a negative supply or charge pump for true zero, a part with a better output, or accept and calibrate the dead zone.

**References.** INA181 §7.3.5 (rail-to-rail output swing, offset × gain), §8.1.2 (Equations 3 and 4); TLV9004 §8.3.3 (rail-to-rail output); MT-035 "Output stages".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-7"]`, or for one run with `--set ANA-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-7.shortfall` | 0.025 V | how much of the wanted output range may be out of reach: a good rail-to-rail output stops about 20 mV short |
| `ANA-7.ttl_high` | 2 V | the level that certainly reads high on an input whose thresholds are not known |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-7` reports on it.

### `ana-7_output_swing`

<div class="berc-sheet" markdown>
![The test schematic ana-7_output_swing](../../assets/schematics/ana-7_output_swing.svg#only-light){ width="2892" }
![The test schematic ana-7_output_swing](../../assets/schematics/ana-7_output_swing-dark.svg#only-dark){ width="2892" }
</div>

```text
  warning    ANA-7 #mm1     U1.1 (1OUT) has to reach 4.95 V for the levels on +3V3, but goes no higher than 3 V with +5V at 5 V
                            part U1, pin U1.1
                            related: net +3V3, net +5V
                            voltage of +3V3 = 3.3 V (derived voltage from the net name)
                            voltage of +5V = 5 V (derived voltage from the net name)
                            U1 output swing = stops 2 V short of the positive supply (datasheet DocID2163 table 3 p. 8, 2 kΩ at 5 V, 1.5 V at 25 °C, 2 V over temperature)
                            fix: an op-amp whose output comes closer to the supply, a wider supply, or a signal offset away from the rail
                            input in1:b0e279fc1c14e827
  warning    ANA-7 #fdp     U2.1 has to reach 0 V for the levels on /LINE, but goes no lower than 50 mV with GND at 0 V
                            part U2, pin U2.1
                            related: net /LINE, net GND
                            voltage of /LINE = 0 V to 2 V (project ana-7_output_swing.berc.toml nets."/LINE".voltage)
                            U2 output swing = stops 50 mV short of the negative supply (datasheet SBOS923I section 5.7 p. 7, 10 kΩ to half the supply)
                            fix: an op-amp whose output comes closer to the supply, a wider supply, or a signal offset away from the rail
                            input in1:74a79030d74e2e3a
  warning    ANA-7 #fkx     U4.1 (1OUT) drives U5.1 (A), which reads high from 2.31 V, but goes no higher than 1.3 V with +3V3 at 3.3 V (estimate)
                            part U4, pin U4.1
                            related: net +3V3, pin U5.1
                            U5.1 high threshold = 2.31 V (assumed CMOS input: low below 0.3, high above 0.7 of the supply)
                            voltage of +3V3 = 3.3 V (derived voltage from the net name)
                            U4 output swing = stops 2 V short of the positive supply (datasheet DocID2163 table 3 p. 8, 2 kΩ at 5 V, 1.5 V at 25 °C, 2 V over temperature)
                            fix: an op-amp whose output comes closer to the supply, a wider supply, or a signal offset away from the rail
                            input in1:888ffe1720d9347e
  warning    ANA-7 #4cg     U6.1 has to reach -3.3 V for the levels on +3V3 and GND, but goes no lower than 20 mV with GND at 0 V
                            part U6, pin U6.1
                            related: net +3V3, net GND
                            voltage of +3V3 = 3.3 V (derived voltage from the net name)
                            U6 output swing = stops 20 mV short of the negative supply (datasheet SBOS833R section 7.10 p. 17, 10 kΩ to half the supply)
                            fix: an op-amp whose output comes closer to the supply, a wider supply, or a signal offset away from the rail
                            input in1:4c707e539ccc7c43
```

<!-- berc:generated-end -->

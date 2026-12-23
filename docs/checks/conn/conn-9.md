# `CONN-9` Bipolar protector on a unipolar signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The direction of each TVS diode from a line to ground, the IC pins right behind it, and other diodes that hold the line at ground.

**What it catches.** A bidirectional TVS on a line that never goes below ground in normal operation (logic, a 0-5 V sensor, a 5 V USB VBUS).

**Why it matters.** A unidirectional diode clamps negative transients at a forward drop, about −0.7 V; a bidirectional one only at its reverse breakdown, −6 V or more for a 5 V part. Many inputs tolerate −0.3 V and a few milliamps (`CONN-2`): a negative ESD or a reversed supply then reaches the protected pin at volts below ground.

**Example.** An SMF5V0CA (bidirectional) on a 5 V VBUS input to a buck converter whose VIN pin is rated −0.3 V: a reversed bench supply or a negative transient is clamped only around −6 V and the converter dies; the SMF5V0A (unidirectional) clamps the same event at a diode drop.

**How to check.** Take the bidirectional protectors, by their description and the `CA` at the end of the part number. The line never goes below ground if a signal pin of an MCU, SoC, FPGA, logic IC or memory, or a supply pin of an IC, is on it with less than 100 Ω between (`series_max`). A line with a bus transceiver, a negative rail, or a range below 0 V in the project file is left out. So is a line that a one-way clamp or another diode from ground already holds. Both settings are chosen values: the datasheet of the IC gives the exact limit below ground.

**Fix.** The unidirectional variant of the same family, working voltage above the signal's maximum.

**References.** SSZB130 §2.2 (polarity: a unidirectional diode "helps protect downstream devices that cannot tolerate a negative voltage"); DS13560 Table 22 (negative injection limit).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-9"]`, or for one run with `--set CONN-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-9.series_max` | 100 ohm | the series resistance between the protector and the IC from which the pin's own clamp diode copes |
| `CONN-9.below_ground_max` | 0.3 V | how far below ground an IC pin is taken to stand |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-9` reports on it.

### `conn-9_two_way_on_logic`

<div class="berc-sheet" markdown>
![The test schematic conn-9_two_way_on_logic](../../assets/schematics/conn-9_two_way_on_logic.svg#only-light){ width="2626" }
![The test schematic conn-9_two_way_on_logic](../../assets/schematics/conn-9_two_way_on_logic-dark.svg#only-dark){ width="2626" }
</div>

```text
  warning    CONN-9 #s5v    D1 and D2 (SMF5.0CA) on /IO1 and /IO2 stay off down to 5 V below ground, while U1.3 (PA0) and U1.4 (PA1) stand about -300 mV: a negative pulse goes into the IC
                            part D1, part D2, part U1
                            related: net /IO1, net /IO2, pin U1.3, pin U1.4
                            lowest voltage an IC pin stands = -300 mV (derived CONN-9 default)
                            standoff voltage = 5 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            direction of D1 = both ways (derived described as bidirectional)
                            direction of D2 = both ways (derived described as bidirectional)
                            fix: the unidirectional type of the same protector, cathode to the line: it conducts from a diode drop below ground
  warning    CONN-9 #fs9    D3 (SMF5.0CA) on +5V stays off down to 5 V below ground, while U2.1 (VIN) stand about -300 mV: a negative pulse goes into the IC
                            part D3, part U2
                            related: net +5V, pin U2.1
                            lowest voltage an IC pin stands = -300 mV (derived CONN-9 default)
                            standoff voltage = 5 V (LITTELFUSE-SMF p. 2) (partdb builtin:littelfuse/smf.toml SMF)
                            direction of D3 = both ways (derived described as bidirectional)
                            fix: the unidirectional type of the same protector, cathode to the line: it conducts from a diode drop below ground
```

CONN-9 also fires on the test schematics of other checks: `conn-2_gpio_protection`, `gnd-5_parts_across_barrier`, `hs-4_pair_asymmetry`, `hs-8_line_capacitance`.

<!-- berc:generated-end -->

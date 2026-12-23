# `DEC-6` Bulk capacitance on a rail below what its regulator or load needs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on RPT-1, NET-5, CFG-2 |

**Missing:** a load step where a resistor sets the frequency, on linear and on boost converters; needs of the load itself.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The capacitors from the output rail of each switching converter to ground, with their voltage rating and dielectric, the minimum output capacitance and the switching frequency in the [part data](../../part-database.md), and the current that the project file states for the rail.

**What it catches.** The output rail of a switching converter with less capacitance than one of these:

- the least that the converter's datasheet asks for
- what a load step takes from a buck converter with a fixed frequency until its control loop answers

For a load step, and for a minimum that the datasheet states as effective capacitance, ceramic capacitors count with what a DC voltage leaves of them. A minimum for the rated value already allows for that loss and is compared with the rated values.

**Why it matters.** Regulators are stable and meet their transient spec only with a minimum output capacitance; loads that switch large currents (radios, motors, SoCs leaving sleep) need charge nearby so the rail stays above their brown-out level until the regulator responds. Ceramics lose much of their capacitance under DC bias, so "22 µF" on the schematic can be 8 µF on the board.

**Example.** A Wi-Fi module on a 3.3 V buck with 2 × 10 µF 6.3 V 0603 X5R: well under 10 µF effective at 3.3 V. Its transmit bursts draw several hundred mA within microseconds, faster than the buck's loop answers, and the rail sags below the module's brown-out threshold at every burst.

**How to check.** Sum the capacitance on the rail, after ferrite beads, fuses and switches too. A capacitor with a bias curve in the part data counts with what the curve leaves. Another class 2 ceramic capacitor (X5R, X7R, or 1 µF and more with no dielectric stated) counts with less: it loses `bias_loss` of its value at its rated voltage, and in proportion below that. The real loss depends on the part and its case size, so such a finding is an estimate. A capacitor with no voltage rating counts in full. Where the rated values or the curves alone prove an effective minimum missed, [RAIL-21](../rail/rail-21.md) reports it and this check does not.

For a load step ΔI, the output needs C ≥ n × ΔI / (f × ΔV): the capacitors alone supply the step for the n switching cycles (`loop_cycles`) that the loop takes to answer. ΔI is `load_step` of the `current` that the project file states for a net of the rail, and ΔV is `max_droop` of the output voltage. The LV14360 datasheet gives three cycles and, in its design example, 5 %. `bias_loss` (0.5) and `load_step` (0.5) are chosen values. Without a stated current, only the datasheet's minimum is checked.

The check says nothing about a rail with a capacitor whose value does not read, about a load step on a converter whose frequency a resistor sets, or about linear regulators: their output capacitors are checked by [RAIL-8](../rail/rail-8.md).

**Fix.** More or larger-case capacitors, a polymer or tantalum bulk capacitor; check the regulator's maximum too (`RAIL-21`).

**References.** LV14360 datasheet SNVSAZ1A §9.2.2.4, Equation 13 (output capacitance for a load step, three clock cycles); AN4488 §8.3 (bulk 4.7-10 µF per rail); MT-101 "Types of decoupling capacitors"; AoE3 chapter 9.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-6"]`, or for one run with `--set DEC-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-6.bias_loss` | 0.5 | the share of its capacitance a class 2 ceramic capacitor loses at its rated voltage; below that in proportion |
| `DEC-6.load_step` | 0.5 | the share of the stated current that the load may switch at once |
| `DEC-6.max_droop` | 0.05 | how far the output may fall in a load step, as a fraction of its voltage |
| `DEC-6.loop_cycles` | 3 | the switching cycles a converter's control loop takes to answer a load step |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-6` reports on it.

### `dec-6_bulk_capacitance`

<div class="berc-sheet" markdown>
![The test schematic dec-6_bulk_capacitance](../../assets/schematics/dec-6_bulk_capacitance.svg#only-light){ width="2813" }
![The test schematic dec-6_bulk_capacitance](../../assets/schematics/dec-6_bulk_capacitance-dark.svg#only-dark){ width="2813" }
</div>

```text
  warning    DEC-6 #jqs     U1 has C1 (4.7 µF, about 3.46 µF at 3.318 V) at its output +3V3_A, and needs about 4.11 µF to fall by no more than 166 mV in a load step of 500 mA, which its loop answers after 3 cycles at 2.2 MHz (estimate)
                            net +3V3_A, part U1
                            related: part C1
                            ceramic capacitor loss at its rated voltage = 50 % (assumed DEC-6.bias_loss)
                            switching frequency = 2.2 MHz (datasheet DS5760-04 p. 10)
                            load step = 50 % of the 1 A of +3V3_A (assumed DEC-6.load_step)
                            largest droop = 5 % (assumed DEC-6.max_droop)
                            control loop response = 3 cycles (assumed DEC-6.loop_cycles)
                            +3V3_A current = 1 A (project dec-6_bulk_capacitance.berc.toml nets."+3V3_A".current)
                            fix: more output capacitance near the load: ceramic capacitors of a higher voltage rating, or a polymer capacitor beside them
                            input in1:99bcdeda671a4a3c
  warning    DEC-6 #cr8     U3 has C3 (100 µF) at its output +5V_C, and needs about 120 µF to fall by no more than 250 mV in a load step of 1.5 A, which its loop answers after 3 cycles at 150 kHz (estimate)
                            net +5V_C, part U3
                            related: part C3
                            switching frequency = 150 kHz (datasheet SNVS124G table 7.9 p. 7)
                            load step = 50 % of the 3 A of +5V_C (assumed DEC-6.load_step)
                            largest droop = 5 % (assumed DEC-6.max_droop)
                            control loop response = 3 cycles (assumed DEC-6.loop_cycles)
                            +5V_C current = 3 A (project dec-6_bulk_capacitance.berc.toml nets."+5V_C".current)
                            fix: more output capacitance near the load: ceramic capacitors of a higher voltage rating, or a polymer capacitor beside them
                            input in1:b19d2431960919c3
```

<!-- berc:generated-end -->

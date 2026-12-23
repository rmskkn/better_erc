# `PAS-13` Switching regulator output capacitor technology not what its compensation assumes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-7, NET-23, NET-24, CFG-5, CFG-6 |

**Missing:** ESR windows; regulators without data on their output capacitor.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, passive technology. **Folds in:** [`RAIL-8`](../rail/rail-8.md).

<!-- berc:facts-end -->

**Looks at.** The kinds of output capacitor that the regulator's part data names (`output_select`), the technology of the capacitors at its output.

**What it catches.** A switching regulator whose loop relies on the ESR zero of an electrolytic or tantalum output capacitor (many voltage-mode and some constant-on-time designs, type II compensation) fitted with ceramics only, or a part made for ceramic outputs (internally compensated current mode with a fixed zero) fitted with a high-ESR bulk capacitor alone.

**Why it matters.** The output capacitor's ESR puts a zero in the loop. Remove it by swapping to MLCCs and the loop loses phase margin and rings or oscillates; constant-on-time parts without ripple injection need some ESR ripple to switch cleanly. The other way round, a high-ESR capacitor on a part designed for ceramics adds ripple and a zero the compensation did not plan for. LDOs are `RAIL-8`'s.

**Example.** A voltage-mode buck controller reference design with a 220 µF electrolytic, rebuilt with 2 × 47 µF MLCCs to save height: it oscillates at light load.

**How to check.** Compare the kinds of capacitor that the regulator's datasheet asks for with the kinds fitted at its output.

better_erc (`erc_checks/src/pas/pas_13.rs`) judges switching converters whose part file has an [`output_select`](../../part-database.md#the-output-capacitors-of-a-switching-regulator) table for the technology. It takes the capacitors from the output to ground, those behind a ferrite bead too. One that is of a named kind is enough. The finding comes when the technology of every one is known, from its order code, part data or footprint, and none is of a named kind. A capacitor behind a resistor up to 10 Ω (`max_series`) keeps the check quiet, because the resistor stands in for the series resistance. So does a second inductor behind the output. A regulator without such a table is not judged: most datasheets recommend a kind and do not exclude the others.

The default of `max_series` is a chosen value: no source states it.

**Fix.** The capacitor technology the design was compensated for, a different compensation network, or ripple injection for COT parts.

**References.** LM2596 data sheet, SNVS124G, section 9.1.3, output capacitor (p. 17: an ESR with an upper and a lower limit, and an unstable loop below it) ([ti.com](https://www.ti.com/lit/ds/symlink/lm2596.pdf)); the regulator's datasheet, output capacitor section.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-13"]`, or for one run with `--set PAS-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-13.max_series` | 10 Ω | the largest resistor between the output and a capacitor that still belongs to the output |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-13` reports on it.

### `pas-13_output_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-13_output_capacitors](../../assets/schematics/pas-13_output_capacitors.svg#only-light){ width="2817" }
![The test schematic pas-13_output_capacitors](../../assets/schematics/pas-13_output_capacitors-dark.svg#only-dark){ width="2817" }
</div>

```text
  warning    PAS-13 #gsn    the loop of U1 is made for wet aluminium electrolytic or aluminium polymer or aluminium hybrid polymer or tantalum capacitors at its output, and +5V_A has only multilayer ceramic ones (C11 and C12)
                            net +5V_A, part U1
                            related: part C11, part C12
                            U1 output capacitor = Low impedance or low-ESR electrolytic or solid tantalum capacitors designed for switching regulator applications must be used (datasheet SNVS124G section 9.1.3 p. 17)
                            C11 = 10 µF, multilayer ceramic (datasheet Murata, Chip Monolithic Ceramic Capacitors catalog (Cat.No.C02E-16), Part Numbering, p. 2-5)
                            C12 = 10 µF, multilayer ceramic (datasheet Murata, Chip Monolithic Ceramic Capacitors catalog (Cat.No.C02E-16), Part Numbering, p. 2-5)
                            fix: an output capacitor of the kind the datasheet asks for (ceramic ones may stay beside it), or a compensation worked out for the fitted ones
                            input in1:7d89d98328290ecb
```

<!-- berc:generated-end -->

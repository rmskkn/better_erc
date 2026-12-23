# `RAIL-8` LDO output capacitor not what the part needs for stability

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, RPT-1 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The capacitors from each linear regulator's output to ground, and the least output capacitance and the series resistance (ESR) range in the [part data](../../part-database.md). Capacitors behind a ferrite or a resistor up to `max_series` count too. The kind of a capacitor comes from its symbol, and from the technology of its MPN when the parts snapshot has it.

**What it catches.** An LDO whose output capacitors together have less than the datasheet minimum. An LDO that needs some ESR to be stable and has ceramic capacitors alone, or a larger ceramic one in front of the capacitor that sits behind a resistor or a ferrite. An LDO made for a low ESR whose capacitance is in tantalum or aluminium capacitors, without enough ceramic beside them.

The ESR of a fitted capacitor is not known, so the last two compare typical values (`ceramic_esr`, `electrolytic_esr`) and are estimates.

**What it leaves out.** An output without any capacitor, which [`DEC-1`](../dec/dec-1.md) reports, and the capacitance a ceramic loses under voltage, which [`RAIL-21`](rail-21.md) covers. A regulator with a capacitor whose value does not read is not judged.

**Why it matters.** An LDO is a feedback loop; the output capacitor and its ESR place a pole and a zero in it. Out of the stable window it oscillates, sometimes only at some load or temperature, and the "noisy rail" is found months later.

**Example.** An NCP1117 needs at least 4.7 µF with an ESR between 33 mΩ and 2.2 Ω. With one 10 µF ceramic, which has a few milliohms, it can oscillate; with a 10 µF tantalum it is stable. A TLV702 is the other way round: it wants a ceramic with an ESR below 200 mΩ.

**How to check.** Add up the capacitors on the LDO's output and compare the sum with the part's minimum. Then compare their ESR with the range or the stability curve in the datasheet. Capacitors behind a resistor or a ferrite count as series resistance only when they add up to at least the capacitance directly at the output (a chosen rule). The series resistances assumed for each kind of capacitor (`ceramic_esr`, `electrolytic_esr`) and `max_series` are chosen values.

**Fix.** Follow the datasheet's capacitor section; X5R/X7R ceramics for modern LDOs, an ESR-tolerant part or a small series resistor where the datasheet asks for ESR.

**References.** SLVA115 §1; SLVA079 §10 (instability of the LDO, Figure 12 stable range of CSR); NCP1117/D p. 9 (output capacitor and ESR limits); TLV702 §8.2.2.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-8"]`, or for one run with `--set RAIL-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-8.ceramic_esr` | 0.02 Ω | the series resistance a ceramic capacitor stays below |
| `RAIL-8.electrolytic_esr` | 0.3 Ω | the series resistance a tantalum or aluminium electrolytic capacitor may have |
| `RAIL-8.max_series` | 10 Ω | the largest resistor between the output and a capacitor that still belongs to the output |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-8` reports on it.

### `rail-8_output_capacitors`

<div class="berc-sheet" markdown>
![The test schematic rail-8_output_capacitors](../../assets/schematics/rail-8_output_capacitors.svg#only-light){ width="2790" }
![The test schematic rail-8_output_capacitors](../../assets/schematics/rail-8_output_capacitors-dark.svg#only-dark){ width="2790" }
</div>

```text
  warning    RAIL-8 #fp9    U1 has 1 µF at its output +2V5_A (C1), and needs at least 4.7 µF to be stable
                            net +2V5_A, part U1
                            related: part C1
                            U1 least output capacitance = 4.7 µF (datasheet NCP1117-D p. 9)
                            fix: the output capacitor the datasheet recommends, close to the output pin
                            input in1:9993f95c41f695a5
  warning    RAIL-8 #knc    U2 needs an output capacitor with at least 33 mΩ of series resistance to be stable, and its output +3V3_B has only ceramic ones (C2) (estimate)
                            net +3V3_B, part U2
                            related: part C2
                            U2 least capacitor series resistance = 33 mΩ (datasheet NCP1117-D p. 9)
                            ceramic capacitor series resistance = below 20 mΩ (assumed RAIL-8.ceramic_esr)
                            fix: a tantalum capacitor within the datasheet's window, or a resistor of that size in series with the ceramic one
                            input in1:35b41149cd91f8da
  warning    RAIL-8 #zhg    U3 needs an output capacitor with at most 200 mΩ of series resistance to be stable, and has the electrolytic C3 on +3V3_C (estimate)
                            net +3V3_C, part U3
                            related: part C3
                            U3 highest capacitor series resistance = 200 mΩ (datasheet SLVSAG6D p. 13)
                            electrolytic capacitor series resistance = up to 300 mΩ (assumed RAIL-8.electrolytic_esr)
                            fix: a ceramic capacitor of the datasheet's value close to the output pin
                            input in1:22559fff17891402
  warning    RAIL-8 #bfa    U9 needs an output capacitor with at least 33 mΩ of series resistance to be stable, and its output +3V3_I has only ceramic ones (C11) (estimate)
                            net +3V3_I, part U9
                            related: part C11
                            U9 least capacitor series resistance = 33 mΩ (datasheet NCP1117-D p. 9)
                            ceramic capacitor series resistance = below 20 mΩ (assumed RAIL-8.ceramic_esr)
                            fix: a tantalum capacitor within the datasheet's window, or a resistor of that size in series with the ceramic one
                            input in1:35b41149cd91f8da
```

RAIL-8 also fires on the test schematics of other checks: `seq-4_soft_start`, `seq-6_hard_turn_on`.

<!-- berc:generated-end -->

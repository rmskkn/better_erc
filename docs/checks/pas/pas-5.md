# `PAS-5` Resistors above about 1 MΩ in a precision divider or bias network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, CFG-2, RPT-6 |

**Missing:** the pin's input current against the network's; the environment.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data, passive roles. **Folds in:** [`ANA-5`](../ana/ana-5.md), [`IO-17`](../io/io-17.md).

<!-- berc:facts-end -->

**Looks at.** The resistor values of the networks whose accuracy counts: feedback, reference and ADC input dividers, the gain resistors of an op-amp that an ADC reads, and dividers in front of an op-amp.

**What it catches.** A divider or bias network made of resistors in the megohm range on a node whose accuracy matters (a voltage measurement, a feedback divider of a low-power regulator, an amplifier bias), where board surface leakage, the resistors' own voltage coefficient and stability, and the input current of the pin it feeds are no longer small against the current in the network.

**Why it matters.** At 10 MΩ a microamp is 10 V; flux residues and humidity on the board give paths of hundreds of megohms to gigaohms, and thick-film chip resistors of high value have larger voltage coefficients and drift. The divider works on the bench, drifts in a humid room, and fails after a cleaning-free rework.

**Example.** A 10 MΩ / 1 MΩ divider measuring a 48 V bus into an ADC on an uncoated board: 100 MΩ of surface leakage in parallel with the 10 MΩ part is a 10 % error.

**How to check.** Report a network with a resistor above `ohms_max` (1 MΩ), once with all such resistors. A feedback divider is not reported if the regulator's datasheet recommends resistors that large, and a reference input that `ANA-5` judges is left to it.

Pull resistors, gate bias and the dividers of enable pins are not judged: they need a level, not an accurate voltage. The input current of the pin is not compared with the current of the network.

The default of `ohms_max` is a chosen value: no source states it.

**Fix.** Lower the impedance (switch the divider if quiescent current was the reason: `LEAK-7`), buffer the node, use thin-film high-value parts, guard and coat the node.

**References.** VPG-TN110 (moisture and shunting); K-RK73B and P-ERJS (TCR of high values); ANA-5 for the pin's input current; LT3045 p. 15 to 16 for guard rings and humidity on high-impedance nodes.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-5"]`, or for one run with `--set PAS-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-5.ohms_max` | 1000000 Ω | the largest resistor of a network whose accuracy counts |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-5` reports on it.

### `pas-5_megohm_dividers`

<div class="berc-sheet" markdown>
![The test schematic pas-5_megohm_dividers](../../assets/schematics/pas-5_megohm_dividers.svg#only-light){ width="2744" }
![The test schematic pas-5_megohm_dividers](../../assets/schematics/pas-5_megohm_dividers-dark.svg#only-dark){ width="2744" }
</div>

```text
  warning    PAS-5 #56n     R1 in the divider at U1.3 (+) is 10 MΩ: moisture and flux residue on the board and the input current of the pin shift the voltage there
                            part R1, pin U1.3
                            R1 = 10 MΩ (sch pas-5_megohm_dividers.kicad_sch)
                            fix: smaller resistors, switched off between readings where their current was the reason; else a buffer, a guard ring and a coated board
                            input in1:d929092fe756ec2b
  warning    PAS-5 #7te     R3 in the feedback divider at U2.5 (FB) is 2.2 MΩ: moisture and flux residue on the board and the input current of the pin shift the voltage there
                            part R3, pin U2.5
                            R3 = 2.2 MΩ (sch pas-5_megohm_dividers.kicad_sch)
                            fix: smaller resistors, switched off between readings where their current was the reason; else a buffer, a guard ring and a coated board
                            input in1:3dc70fd39a3487f7
```

PAS-5 also fires on the test schematics of other checks: `pas-40_mixed_grades`, `rail-7_feedback_dividers`.

<!-- berc:generated-end -->

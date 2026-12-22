# `DRV-5` MOSFET inverter: gate resistor against Cgd coupling

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The FET inverter topology.

**What it catches.** A MOSFET used as a logic inverter (source to ground, drain pulled up by a resistor and feeding an input) whose gate is driven straight from a fast logic pin with no series resistor.

**Why it matters.** The gate-drain capacitance Cgd couples the gate edge into the drain node. While the FET is on the drain is held; once it turns off, the rest of the falling gate edge is coupled through Cgd into a drain node held only by the pull-up, and drives it below ground for a moment. The receiving input sees a negative spike (into its clamp diode) and a glitch at the edge, worse with large FETs and weak pull-ups.

**Example.** A BSS138 inverting an MCU reset output into an open-drain enable with a 100 kΩ pull-up: on the fast falling edge from the MCU the enable dips below ground and the downstream part sees an extra edge.

**How to check.** N-channel FETs with source on a ground, a resistor from drain to a rail, gate on a net driven by a logic output with no series resistor, and the drain reaching an input: an IC pin that is not a power pin or an output, or a connector pin, on the drain or one resistor away. A drain with only a load to a rail (a bleed resistor, a switched load) has no input to disturb and is not reported.

**Fix.** A gate series resistor (100 Ω to 1 kΩ) to slow the gate edge, a stronger pull-up, or a logic inverter.

**References.** SLUA618 §2.3 (Miller capacitance), §3.5 "dv/dt Protection"; Toshiba gate drive §4.4.3 "Gate malfunction prevention" (Figure 4.9, coupling through Cgd).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-5` reports on it.

### `drv-5_bleed_load`

<div class="berc-sheet" markdown>
![The test schematic drv-5_bleed_load](../../assets/schematics/drv-5_bleed_load.svg#only-light){ width="1512" }
![The test schematic drv-5_bleed_load](../../assets/schematics/drv-5_bleed_load-dark.svg#only-dark){ width="1512" }
</div>

```text
  warning    DRV-5 #wdp     Q2 inverts with a pull-up on /INV_A_OUT, and its gate /INV_A is driven straight by U1.4 (PA1): the gate edge couples through Cgd and drives the drain below ground
                            net /INV_A, part Q2
                            related: net /INV_A_OUT, pin U1.4, pin U1.6
                            fix: a gate series resistor (100 Ω to 1 kΩ), a stronger pull-up, or a logic inverter
  warning    DRV-5 #mzr     Q3 inverts with a pull-up on /INV_B_D, and its gate /INV_B is driven straight by U1.5 (PA2): the gate edge couples through Cgd and drives the drain below ground
                            net /INV_B, part Q3
                            related: net /INV_B_D, pin U1.5, pin U1.7
                            fix: a gate series resistor (100 Ω to 1 kΩ), a stronger pull-up, or a logic inverter
```

### `drv-5_inverter_gate_resistor`

<div class="berc-sheet" markdown>
![The test schematic drv-5_inverter_gate_resistor](../../assets/schematics/drv-5_inverter_gate_resistor.svg#only-light){ width="2515" }
![The test schematic drv-5_inverter_gate_resistor](../../assets/schematics/drv-5_inverter_gate_resistor-dark.svg#only-dark){ width="2515" }
</div>

```text
  warning    DRV-5 #y3j     Q1 inverts with a pull-up on /EN_OUT, and its gate /RST_MCU is driven straight by U1.3 (PA0): the gate edge couples through Cgd and drives the drain below ground
                            net /RST_MCU, part Q1
                            related: net /EN_OUT, pin U1.3, pin U2.3
                            fix: a gate series resistor (100 Ω to 1 kΩ), a stronger pull-up, or a logic inverter
```

DRV-5 also fires on the test schematics of other checks: `drv-20_on_resistance`.

<!-- berc:generated-end -->

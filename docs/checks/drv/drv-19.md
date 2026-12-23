# `DRV-19` No gate resistor between a gate driver and a MOSFET

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The outputs of gate drivers (part data, or else the symbol's description) and the transistor gates on the same net.

**What it catches.** A gate driver output connected straight to a MOSFET gate with no series resistor.

**Why it matters.** The gate loop (driver output, trace, gate capacitance, return) is a series LC; without resistance it rings at every edge, which shows as EMI, gate overshoot beyond VGS(max) (`DRV-10`) and false turn-on. The gate resistor also sets the switching speed, the one knob for trading losses against EMI. A footprint with 0 Ω costs nothing and saves a rework.

**Example.** A UCC27517 driving a power FET 3 cm away with no gate resistor: the gate rings at 50 MHz with a 3 V overshoot, the board fails radiated emissions at that frequency.

**How to check.** The check reports a driver output and a gate on one net. Any part in series, a 0 Ω resistor included, puts the gate on another net and is accepted. So is a split output that has a resistor in one of its two halves. A controller that drives external MOSFETs is judged only when its symbol or its part data calls it a gate driver.

**Fix.** A gate resistor (typically 2-20 Ω) close to the gate, optionally with a diode across it for a faster turn-off.

**References.** SLUA618 §2.8 "Effects of Parasitic Components", §3.1 "PWM Direct Drive"; Toshiba gate drive §4.3 "Gate resistors and switching characteristics", §4.4.2 "Optimal gate resistor".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-19` reports on it.

### `drv-19_gate_resistor`

<div class="berc-sheet" markdown>
![The test schematic drv-19_gate_resistor](../../assets/schematics/drv-19_gate_resistor.svg#only-light){ width="2863" }
![The test schematic drv-19_gate_resistor](../../assets/schematics/drv-19_gate_resistor-dark.svg#only-dark){ width="2863" }
</div>

```text
  suggestion DRV-19 #bcy    gate driver output U1.5 (OUT) is wired straight to the gate of Q1: nothing damps the gate loop or sets the switching speed
                            part Q1, pin U1.5
                            related: net /OUT_1
                            U1 type = gate driver (partdb builtin:ti/ucc27517a.toml UCC27517A)
                            fix: a gate resistor of a few ohms close to each gate, or a 0 Ω footprint to tune it later
  suggestion DRV-19 #r09    gate driver output U5.5 (OUT) is wired straight to the gate of Q5: nothing damps the gate loop or sets the switching speed
                            part Q5, pin U5.5
                            related: net /OUT_5
                            U5 type = gate driver (derived gate driver from the symbol's description)
                            fix: a gate resistor of a few ohms close to each gate, or a 0 Ω footprint to tune it later
```

DRV-19 also fires on the test schematics of other checks: `drv-16_bootstrap`, `io-11_gate_pulls`.

<!-- berc:generated-end -->

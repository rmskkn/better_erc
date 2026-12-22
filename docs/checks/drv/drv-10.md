# `DRV-10` Gate drive beyond VGS(max)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** VGS(max) of each MOSFET (part data) and the largest gate-source voltage of any state of its drivers, with the rails at their highest and a gate zener counted. The gate voltage comes from the logic pins, transistors and buttons that drive the gate and from its pull resistors and dividers.

**What it catches.** A MOSFET whose gate-source voltage can exceed its VGS(max) rating (typically ±8, ±12 or ±20 V): most often a high-side PMOS on a rail above 20 V with its gate pulled to ground to turn it on.

**Why it matters.** The gate oxide is thin; above VGS(max) it breaks down, the gate shorts to the source or drain, and the FET fails on or off, often taking the driver with it. It may survive the first power-up and fail weeks later.

**Example.** A PMOS (±20 V gate) on a 24 V input with its gate pulled to ground by an NPN: VGS = −24 V. On B153A the PMOS Q102 switches VBUS, which can reach 20 V after USB PD, and its gate is clamped by a 5V6 zener D101 so VGS stays within rating whatever VBUS is.

**How to check.** For each FET, the extreme gate and source voltages from the rails and drive levels (`NET-5`, `NET-7`) against VGS(max) from the part data. A zener between gate and source limits the voltage to its own. The check reports nothing for a gate level that is not known, when the source is on no rail or ground with a known voltage, or when the part database has no figure for the transistor. A P-channel MOSFET whose gate only resistors hold is left to `PIN-17`.

**Fix.** A zener (and a resistor) from gate to source, a divider in the gate drive, or a FET with a higher gate rating.

**References.** AN11158 §2.4 "Limiting values" (Table 3, VGS); SLUA618 §5.1.1 "P-Channel Direct Drive"; B153A review notes §10 (Q102, D101).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-10` reports on it.

### `drv-10_gate_rating`

<div class="berc-sheet" markdown>
![The test schematic drv-10_gate_rating](../../assets/schematics/drv-10_gate_rating.svg#only-light){ width="2541" }
![The test schematic drv-10_gate_rating](../../assets/schematics/drv-10_gate_rating-dark.svg#only-dark){ width="2541" }
</div>

```text
  error      DRV-10 #h5n    Q1 sees up to 24 V between gate and +24V (gate set by Q2.3 (D)), above its rating of ±20 V
                            net /GATE1, part Q1
                            related: net +24V, net /LOAD1, pin Q2.3
                            Q1 type = P-channel MOSFET (derived class from the library symbol)
                            +24V voltage = 24 V (derived voltage from the net name)
                            Q1 VGS(max) = 20 V (VISHAY-72567 p. 1) (partdb builtin:vishay/si7461dp.toml SI7461DP)
                            fix: a zener from gate to source with a resistor in the gate drive, a divider in the gate drive, or a MOSFET with a higher gate rating
                            input in1:b4cf31f71d0c2b6c
  error      DRV-10 #r4g    Q7 sees up to 24 V between gate and GND (gate set by resistors), above its rating of ±20 V
                            net /GATE7, part Q7
                            related: net /LOAD7, net GND
                            Q7 type = N-channel MOSFET (derived class from the library symbol)
                            +24V voltage = 24 V (derived voltage from the net name)
                            Q7 VGS(max) = 20 V (PSMN4R8 p. 2) (partdb builtin:nexperia/psmn4r8-100bse.toml PSMN4R8-100BSE)
                            fix: a zener from gate to source with a resistor in the gate drive, a divider in the gate drive, or a MOSFET with a higher gate rating
                            input in1:b79c7d7254c2fd48
```

DRV-10 also fires on the test schematics of other checks: `pin-17_reverse_switch_gates`.

<!-- berc:generated-end -->

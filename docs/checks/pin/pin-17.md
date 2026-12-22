# `PIN-17` PMOS reverse-polarity switch beyond Vgs(max), or not fully on at low input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data. **Folds in:** [`DRV-10`](../drv/drv-10.md).

<!-- berc:facts-end -->

**Looks at.** P-channel MOSFETs in series with a power input with their drain towards the connector, the resistors and zener on their gate, the voltage of the input, and VGS(max) and the lowest VGS of the on-resistance in the part data.

**What it catches.** A PMOS reverse-polarity switch whose gate is pulled to ground on an input above the FET's maximum gate-source voltage, with no zener from gate to source and no divider; or a FET whose on-resistance is specified only at a gate voltage above what the input gives, usually a standard-threshold FET on 5 V or less. Only this circuit is judged here: a gate that a transistor or a logic pin drives, and every other MOSFET, is `DRV-10`'s.

**Why it matters.** With the gate tied to ground, Vgs equals the input voltage. Above Vgs(max) the gate oxide breaks down, usually the first time the input spikes, and the FET fails short (or open). At low input the opposite fails: a FET specified at Vgs = −10 V carries the load on its body diode or in its linear region, drops a volt and overheats.

**Example.** An AO3401A (VDS −30 V, VGS ±12 V) as reverse protection on a 24 V input with its gate to ground through 10 kΩ sees −24 V on the gate. On a 3.3 V input, a PMOS whose Rds(on) is given only at −10 V and whose threshold can be −4 V never fully conducts; the same AO3401A is specified down to −2.5 V and is the right choice there.

**How to check.** Take each P-channel MOSFET whose drain a power input (`PIN-1`) reaches through fuses, ferrites, inductors, small resistors and diodes, and whose gate only resistors hold: to ground, or to ground and to the source or drain as a divider. The gate-source voltage is the input voltage times the divider's share, and no more than the voltage of a zener from gate to source. At the highest input it must not exceed VGS(max); at the lowest it must reach the voltage the on-resistance is specified from. The input voltage is the range in the project file, else the voltage in the net's name: state the range of a vehicle or battery input under `[nets]`. A part without part data, an input without a voltage, a zener of unknown voltage or anything else on the gate is not judged.

**Fix.** A zener from gate to source (10-12 V for a ±20 V FET, lower for ±12 V) with a gate resistor, or a gate divider; at low inputs a logic-level FET with Rds(on) specified at 2.5 V or less, or an ideal-diode controller with a charge pump.

**References.** SLVA862A §3.8 (P-MOSFET with Zener diode and resistor, Figure 14(b)); SLVAE57 §4.1; AO3401A datasheet, Alpha & Omega (absolute maximum ratings, RDS(ON) conditions) [aosmd.com](https://www.aosmd.com/res/datasheets/AO3401A.pdf).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-17` reports on it.

### `pin-17_reverse_switch_gates`

<div class="berc-sheet" markdown>
![The test schematic pin-17_reverse_switch_gates](../../assets/schematics/pin-17_reverse_switch_gates.svg#only-light){ width="2205" }
![The test schematic pin-17_reverse_switch_gates](../../assets/schematics/pin-17_reverse_switch_gates-dark.svg#only-dark){ width="2205" }
</div>

```text
  error      PIN-17 #n56    Q1 protects +24V_A against reversed polarity with its gate held to ground: up to 24 V between gate and source, above its rating of ±12 V
                            net +24V_A, part Q1
                            related: net +24V_A2, net /GATE_A, part R1
                            +24V_A voltage = 24 V (derived voltage from the net name)
                            Q1 VGS(max) = 12 V (AO3401A p. 1) (partdb builtin:aos/ao3401a.toml AO3401A)
                            fix: a zener from gate to source below the rating with a resistor from gate to ground, or a resistor from gate to source that divides the voltage
                            input in1:b580daa61caaf9bd
  error      PIN-17 #twm    Q2 protects +3V3_B against reversed polarity with only 3.3 V between gate and source, but its on-resistance is specified from 4.5 V up: it may not turn fully on
                            net +3V3_B, part Q2
                            related: net +3V3_B2, net /GATE_B, part R2
                            +3V3_B voltage = 3.3 V (derived voltage from the net name)
                            Q2 lowest VGS of RDS(on) = 4.5 V (VISHAY-72567 p. 2) (partdb builtin:vishay/si7461dp.toml SI7461DP)
                            fix: a MOSFET with its on-resistance specified at this voltage, or an ideal-diode controller
                            input in1:1f9682d62d3e69ef
```

<!-- berc:generated-end -->

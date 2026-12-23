# `SEQ-6` Power switch turning hard on into a capacitive load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10, CFG-2 |

**Missing:** load-switch ICs, N-channel switches, supplies from a connector.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** P-channel MOSFETs between a supply that a converter on the board makes and a load, with no capacitor at the gate: the resistors to the gate, the gate charge, and the capacitors on both sides.

**What it catches.** A P-channel MOSFET that connects a load to a supply of the board with nothing to slow its turn-on: the gate is driven through a small resistor, and the capacitors behind the switch are large against those in front of it.

**Why it matters.** The load's capacitance charges through the switch's on-resistance only: amperes for microseconds. That current comes out of the board's own input capacitance, so the source dips and the board's own parts brown out or reset. Slow turn-on with fast turn-off is the right shape: a ramp limits inrush, a quick off still protects in a fault.

**Example.** A board switches VBUS to its USB-C receptacle with a MOSFET that turns hard on, and the device plugged in there has more than 110 µF on its input: the source dips and the USB hub on the board resets. A 10 Ω resistor in series limits the inrush current. The better fix is a slow turn-on with a still fast turn-off (a gate RC with a diode across the resistor, or a load switch with soft start).

**How to check.** Take the longest time the gate can need: 2.3 time constants of the resistors on the way to its driver, with the gate charge from the part data or 100 nC. When it is below `supply_response` (100 µs), the load is charged out of the capacitors in front of the switch. The supply then loses the share that the load has in all the capacitance. Report a share above `dip_max` (10 %), unless the converter's rated current is enough for the inrush. A connector behind the switch counts as 10 µF (`connector_load`), which makes the finding an estimate. N-channel switches, load-switch ICs and a supply that comes from a connector are not judged. The dip of 10 % (`dip_max`), the supply's response time of 100 µs (`supply_response`), the gate charge of 100 nC (`gate_charge`) and the driver's 50 Ω (`driver_resistance`) are chosen values for parts without data. `connector_load` (10 µF) is the largest load a USB device may put on VBUS (USB 2.0 §7.2.4.1).

**Fix.** Gate RC (Cgs plus a series resistor, a diode across the resistor for fast turn-off), a load switch with adjustable rise time, or a hot-swap controller.

**References.** SLVA670 §2, §4.1 (response with and without slew-rate control); SLVA716 §2.2; SLVA883 §3.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-6"]`, or for one run with `--set SEQ-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-6.dip_max` | 0.1 | the share of its voltage that the supply may lose to the capacitors of the load |
| `SEQ-6.supply_response` | 0.0001 s | the time in which the supply in front of the switch makes up for the charge: a slower turn-on passes |
| `SEQ-6.gate_charge` | 0.0000001 C | the gate charge taken for a MOSFET whose part data gives none |
| `SEQ-6.driver_resistance` | 50 ohm | the output resistance taken for what drives the gate |
| `SEQ-6.connector_load` | 0.00001 F | the capacitance taken for what is plugged into a connector behind the switch: USB allows a device 10 µF. 0 leaves connectors out |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-6` reports on it.

### `seq-6_hard_turn_on`

<div class="berc-sheet" markdown>
![The test schematic seq-6_hard_turn_on](../../assets/schematics/seq-6_hard_turn_on.svg#only-light){ width="2781" }
![The test schematic seq-6_hard_turn_on](../../assets/schematics/seq-6_hard_turn_on-dark.svg#only-dark){ width="2781" }
</div>

```text
  warning    SEQ-6 #yqb     Q1 turns on with nothing to slow its gate: C1 charge within 483 ns with 1.04 kA or more, and /SUP_1 drops by about 3.4 V (estimate)
                            net /LOAD_1, part Q1
                            related: net /GATE_1, net /SUP_1, part C1, part C11, part R1, part U1, pin Q11.3
                            /SUP_1 voltage = 5 V (sch seq-6_hard_turn_on.kicad_sch)
                            Q1 gate charge = 7 nC (datasheet AO3401A p. 2, at 4.5 V)
                            driver resistance = 50 Ω (assumed SEQ-6.driver_resistance)
                            largest dip = 10 % (derived SEQ-6 default)
                            load capacitance = 100 µF (derived the nominal values of C1)
                            /SUP_1 capacitance = 47 µF (derived the nominal values of C11)
                            /SUP_1 supply current = 1 A (datasheet NCP1117-D p. 1)
                            fix: a larger resistor to the gate with a capacitor from gate to drain, and a diode across the resistor for a fast turn-off; or a load switch with a set rise time
                            input in1:03710765587ee675
  warning    SEQ-6 #4v4     Q2 turns on with nothing to slow its gate: the capacitors behind J2 charge within 483 ns with 104 A or more, and /SUP_2 drops by about 1.56 V (estimate)
                            net /LOAD_2, part Q2
                            related: net /GATE_2, net /SUP_2, part C12, part J2, part R2, part U2, pin Q12.3
                            /SUP_2 voltage = 5 V (sch seq-6_hard_turn_on.kicad_sch)
                            Q2 gate charge = 7 nC (datasheet AO3401A p. 2, at 4.5 V)
                            driver resistance = 50 Ω (assumed SEQ-6.driver_resistance)
                            largest dip = 10 % (derived SEQ-6 default)
                            /SUP_2 capacitance = 22 µF (derived the nominal values of C12)
                            capacitance behind J2 = 10 µF (assumed SEQ-6.connector_load)
                            /SUP_2 supply current = 1 A (datasheet NCP1117-D p. 1)
                            fix: a larger resistor to the gate with a capacitor from gate to drain, and a diode across the resistor for a fast turn-off; or a load switch with a set rise time
                            input in1:9389638526bf63bc
```

SEQ-6 also fires on the test schematics of other checks: `mem-12_card_power`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-9_switched_supplies`.

<!-- berc:generated-end -->

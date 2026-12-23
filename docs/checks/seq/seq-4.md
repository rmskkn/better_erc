# `SEQ-4` Soft-start circuit with a MOSFET or resistor as load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10, CFG-2 |

**Missing:** N-channel switches, bypassed inrush resistors, heat with a gate-source capacitor.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** P-channel MOSFETs between a supply that a converter on the board makes and a load, with a capacitor at the gate; the capacitors on both sides, the current that the project states for the load, and the single-pulse power of the MOSFET.

**What it catches.** A discrete soft start (a MOSFET with an RC at its gate) that is still too fast for the capacitors behind it, or so slow that the MOSFET overheats during the ramp.

**Why it matters.** The ramp of a gate-RC soft start depends on the FET's Miller plateau and the load: a resistive load and a capacitive one give very different inrush currents and FET dissipation during the ramp. A soft start that is too slow cooks the FET in its linear region; one that is too fast does nothing. An inrush resistor that is never bypassed drops the rail under load.

**Example.** A PMOS (AO3401) with 100k gate-source and 1 µF gate capacitor switching 12 V into a board with 470 µF and 1 A of resistive load: the gate time constant is 100 ms, the FET spends tens of milliseconds in its linear region at several watts, beyond the SOA of a SOT-23 part.

**How to check.** Too fast: as `SEQ-6`, with the gate capacitor in the time constant. Too slow: a capacitor from gate to drain makes the output rise in `C · V · R / (V - Vth)` or more. During that time the MOSFET turns a sixth of the full load power into heat on average when the load is a resistor, and `C · V² / 2` for the capacitors on top. Compare that with the single-pulse power curve in the part data (`[part.pulse_power]`). The load current comes from `current` of the net in `berc.toml`. The time of a capacitor from gate to source depends on the MOSFET's transconductance, so its heat is not judged. The dip of 10 % (`dip_max`), the supply's response time of 100 µs (`supply_response`), the gate charge of 100 nC (`gate_charge`) and the driver's 50 Ω (`driver_resistance`) are chosen values for parts without data. `connector_load` (10 µF) is the largest load a USB device may put on VBUS (USB 2.0 §7.2.4.1).

**Fix.** Size the RC for the load, check the FET's safe operating area, or use a load switch or hot-swap controller with a specified slew rate.

**References.** SLVA716 §2.2 and §3.3 (adding a resistor to slow the rise time); SLVA670 §3.2 (discrete implementation), §4 (application examples: rise time from the inrush limit).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SEQ-4"]`, or for one run with `--set SEQ-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SEQ-4.dip_max` | 0.1 | the share of its voltage that the supply may lose to the capacitors of the load |
| `SEQ-4.supply_response` | 0.0001 s | the time in which the supply in front of the switch makes up for the charge: a slower turn-on passes |
| `SEQ-4.gate_charge` | 0.0000001 C | the gate charge taken for a MOSFET whose part data gives none |
| `SEQ-4.driver_resistance` | 50 ohm | the output resistance taken for what drives the gate |
| `SEQ-4.connector_load` | 0.00001 F | the capacitance taken for what is plugged into a connector behind the switch: USB allows a device 10 µF. 0 leaves connectors out |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SEQ-4` reports on it.

### `seq-4_soft_start`

<div class="berc-sheet" markdown>
![The test schematic seq-4_soft_start](../../assets/schematics/seq-4_soft_start.svg#only-light){ width="2774" }
![The test schematic seq-4_soft_start](../../assets/schematics/seq-4_soft_start-dark.svg#only-dark){ width="2774" }
</div>

```text
  warning    SEQ-4 #cks     the soft start of Q1 with C41 is too fast for its load: C1 charge within 828 ns with 604 A or more, and /SUP_1 drops by about 3.4 V (estimate)
                            net /LOAD_1, part Q1
                            related: net /GATE_1, net /SUP_1, part C1, part C11, part C41, part R1, part U1, pin Q11.3
                            /SUP_1 voltage = 5 V (sch seq-4_soft_start.kicad_sch)
                            Q1 gate charge = 7 nC (datasheet AO3401A p. 2, at 4.5 V)
                            driver resistance = 50 Ω (assumed SEQ-4.driver_resistance)
                            largest dip = 10 % (derived SEQ-4 default)
                            load capacitance = 100 µF (derived the nominal values of C1)
                            /SUP_1 capacitance = 47 µF (derived the nominal values of C11)
                            /SUP_1 supply current = 1 A (datasheet NCP1117-D p. 1)
                            fix: a larger resistor or capacitor at the gate
                            input in1:31bbe47096adde45
  warning    SEQ-4 #d9z     the soft start of Q2 with C42 takes 230 ms or more: with the 3 A of /LOAD_2 it turns 6.01 W into heat on average, and Q2 stands 3 W for that long (estimate)
                            net /LOAD_2, part Q2
                            related: net +12V, net /GATE_2, part C2, part C42, part R2, part U2, pin Q12.3
                            +12V voltage = 12 V (partdb builtin:ti/lm2596.toml LM2596)
                            /LOAD_2 current = 3 A (project seq-4_soft_start.berc.toml nets."/LOAD_2".current)
                            Q2 single pulse of 230 ms = 3 W (datasheet AO3401A figure 10 p. 4, read from the graph, TA = 25 °C, on 1 in² of 2 oz copper)
                            Q2 lowest gate threshold = 500 mV (datasheet AO3401A p. 2)
                            load during the ramp = a resistor (assumed SEQ-4: the load draws current from the start of the ramp)
                            fix: a smaller resistor or capacitor at the gate, as fast as the supply allows, or a larger MOSFET
                            input in1:6a5e4bd5c84f3ca3
```

<!-- berc:generated-end -->

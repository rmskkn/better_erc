# `DRV-15` Half bridge driven by one signal and its inverter, no dead time

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-6, NET-10, RPT-14 |

**Missing:** bipolar bridges, a shunt under the low side, dead time made by firmware.

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Nodes with a MOSFET to a rail and one to ground, and the resistors, NOT gates and transistor inverters between their gates and the signals.

**What it catches.** A half bridge whose high-side and low-side gates are driven by one PWM signal and its logic inverse (an inverter gate, a transistor inverter), with nothing that inserts a delay between one FET turning off and the other turning on.

**Why it matters.** FETs turn off more slowly than they turn on. With complementary drive and no dead time, both are on at once during every edge: shoot-through, a short from the rail to ground through both FETs, limited only by their resistance. The FETs heat, the supply sees current spikes, and at higher voltages they fail.

**Example.** A motor half bridge with the low side driven through a 74LVC1G04 from the high side's PWM: the inverter's few nanoseconds of delay are far shorter than the FET's turn-off time, both conduct at every edge.

**How to check.** Follow both gates back through resistors, through a NOT gate (a unit of a logic part with one input and one output drawn with an inversion bubble) and through an N-channel or NPN transistor with a pull-up. When both ways meet at one signal, with an inverter on the way, and the two MOSFETs conduct at opposite levels of it, they switch over at the same edge. A capacitor, a diode or an inductor on the way may make the dead time, so such a bridge is not reported. Gates that an MCU or a gate driver drives are not judged, and neither is a push-pull pair with both gates on one net.

**Fix.** A half-bridge driver with dead time, two PWM channels with dead-time insertion (complementary timer outputs), or an RC-diode delay on each turn-on.

**References.** AN2007-04 §1.1 "Reason of IGBT bridge shoot through", §2 "Calculate proper dead time"; Wikipedia, H-bridge "General" (shoot-through).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-15` reports on it.

### `drv-15_no_dead_time`

<div class="berc-sheet" markdown>
![The test schematic drv-15_no_dead_time](../../assets/schematics/drv-15_no_dead_time.svg#only-light){ width="2757" }
![The test schematic drv-15_no_dead_time](../../assets/schematics/drv-15_no_dead_time-dark.svg#only-dark){ width="2757" }
</div>

```text
  warning    DRV-15 #32b    Q1 and Q2 switch /NODE_1 in turn, both from /HG_1 with U1 in between and no dead time: at each edge both conduct, a short from +5V to GND
                            net /NODE_1, part Q1, part Q2
                            related: net +5V, net /HG_1, net /LG_1, net GND, part U1
                            fix: a half-bridge driver with dead time, or two complementary timer outputs with dead time
  warning    DRV-15 #c8v    Q3 and Q4 switch /NODE_2 in turn, both from /PWM_2 with Q11 and U2 in between and no dead time: at each edge both conduct, a short from +12V to GND
                            net /NODE_2, part Q3, part Q4
                            related: net +12V, net /HG_2, net /LG_2, net /PWM_2, net GND, part Q11, part U2
                            fix: a half-bridge driver with dead time, or two complementary timer outputs with dead time
```

<!-- berc:generated-end -->

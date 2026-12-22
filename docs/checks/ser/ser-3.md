# `SER-3` CAN terminator based on MOSFETs or SSRs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The CANH and CANL lines of each transceiver, followed through chokes, fuses, ties and series resistors up to 47 Ω, and the parts on every way from one line to the other over 100 to 130 Ω.

**What it catches.** A switchable CAN termination whose switch is a MOSFET pair, an analog switch or a solid-state relay (photo-MOS) in series with the 120 Ω.

**Why it matters.** The termination sits on the bus lines, which in a fault see the supply wires of the harness (12 V or 24 V; transceivers such as the TCAN1042 are built to survive ±58 V to ±70 V on the bus). A semiconductor switch has to block those in both polarities, its capacitance and leakage load the bus when "off", its on-resistance adds to the 120 Ω and varies with temperature, and its gate drive must reference a node that moves with the CAN common mode. An SSR also has an output capacitance of tens of pF that unbalances the pair. The bus "works on the bench" and fails at the first ground shift or miswire.

**Example.** A CAN adapter switches its split termination (2 × 60 Ω and a 4.7 nF centre capacitor) with a pair of BSS138 back-to-back driven from the MCU: the CANL side swings below the FET's source and the body diodes conduct. A double-coil latching DPDT signal relay, its set and reset coils driven by two FETs, does the same job with no leakage and no gate drive on the bus side, and the setting survives power-off.

**How to check.** Search the ways from CANH to CANL over one resistor or two halves. A way that leads through a MOSFET, a bipolar transistor, an analog switch, a load switch, an isolator or a relay whose symbol says solid state or photo-MOS is reported, one finding per bus. A mechanical relay, a jumper and a switch are right. A way over a connector or an IC of unknown function is left alone, because it may belong to another bus. The check does not compare the switch's blocking voltage with the transceiver's bus fault rating.

**Fix.** A signal relay, a solder jumper or a DIP switch; or a CAN transceiver with switchable termination built in. If a semiconductor switch is a must, check its blocking voltage against the transceiver's bus fault rating and its off capacitance against the bit rate.

**References.** TCAN1042H §10.2.2.1 (CAN Termination); SLOA101 §5 (the CAN bus); ADM3050E features (±40 V bus fault protection); ISO 11898-2:2016.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-3"]`, or for one run with `--set SER-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-3.min_termination` | 100 ohm | the least resistance between CANH and CANL that counts as a termination |
| `SER-3.max_termination` | 130 ohm | the largest resistance between CANH and CANL that counts as a termination |
| `SER-3.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-3` reports on it.

### `ser-3_can_termination_switch`

<div class="berc-sheet" markdown>
![The test schematic ser-3_can_termination_switch](../../assets/schematics/ser-3_can_termination_switch.svg#only-light){ width="3990" }
![The test schematic ser-3_can_termination_switch](../../assets/schematics/ser-3_can_termination_switch-dark.svg#only-dark){ width="3990" }
</div>

```text
  warning    SER-3 #88c     CAN bus of U3: K3 switches the termination R4: a semiconductor there must block the bus fault voltage in both directions, and its capacitance and leakage load the bus
                            part K3
                            related: net /CAN3_H, net /CAN3_L, part R4, part U3
                            fix: a signal relay, a jumper or a DIP switch in its place, or a transceiver with a switchable termination inside
  warning    SER-3 #b45     CAN bus of U1: Q1 switches the termination R1: a semiconductor there must block the bus fault voltage in both directions, and its capacitance and leakage load the bus
                            part Q1
                            related: net /CAN1_H, net /CAN1_L, part R1, part U1
                            fix: a signal relay, a jumper or a DIP switch in its place, or a transceiver with a switchable termination inside
  warning    SER-3 #mke     CAN bus of U2: Q2 and Q3 switch the termination R2 and R3: a semiconductor there must block the bus fault voltage in both directions, and its capacitance and leakage load the bus
                            part Q2, part Q3
                            related: net /CAN2_H, net /CAN2_L, part R2, part R3, part U2
                            fix: a signal relay, a jumper or a DIP switch in its place, or a transceiver with a switchable termination inside
```

<!-- berc:generated-end -->

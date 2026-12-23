# `SER-3` CAN terminator based on MOSFETs or SSRs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The CANH and CANL lines of each transceiver, followed through chokes, fuses, ties and series resistors up to 47 Ω, and the parts on every way from one line to the other over 100 to 130 Ω.

**What it catches.** A switchable CAN termination whose switch is a MOSFET pair, an analog switch or a solid-state relay (photo-MOS) in series with the 120 Ω.

**Why it matters.** The switch sits on the bus lines and has to live with what the transceiver lives with.

- **Bus faults.** A TCAN1042 survives ±58 V on the bus and between its lines, the H variants ±70 V. Common switches are rated for less than the H variants: a BSS138 for 50 V, the photorelays G3VM-61 and AQY282S for 60 V. One MOSFET blocks in one direction only, because its body diode conducts in the other.
- **On-resistance.** It adds to the 120 Ω and varies from part to part and with temperature. Photorelays for a higher voltage have more of it: the 350 V AQY280S has 20 Ω, 25 Ω at most. The ISOM8610 (70 V) has about 6 Ω, and up to 13 Ω over temperature at its lowest drive current. A signal relay contact starts at 75 mΩ or less.
- **Common mode.** The lines move against the board's ground: the receiver of a TCAN1042 works at ±30 V. The gate of a MOSFET has to follow them. A photorelay drives its own gates, but its rating still counts: TI states ±12 V of common mode for the ISOM8610 as a CAN termination.
- **No power.** A normally open photorelay needs its LED current, and a MOSFET its gate voltage. When the node loses power, the termination is gone, though two must always exist on the bus. A solder jumper, a switch and a latching relay keep their setting.

The off capacitance is a small load: 8 pF at most for the ISOM8610 at 60 V, 25 pF at most for a BSS138 at 10 V.

**Example.** A CAN adapter switches its split termination (2 × 60 Ω and a 4.7 nF centre capacitor) with a pair of BSS138 back-to-back driven from the MCU. A fault that the ±70 V transceiver survives breaks the 50 V MOSFETs, and the gate voltage changes with the common mode of the bus. A double-coil latching DPDT signal relay, its set and reset coils driven by two FETs, does the same job with no gate drive on the bus side, and the setting survives power-off.

**How to check.** Search the ways from CANH to CANL over one resistor or two halves. A way that leads through a MOSFET, a bipolar transistor, an analog switch, a load switch, an isolator or a relay whose symbol says solid state or photo-MOS is reported, one finding per bus. A mechanical relay, a jumper and a switch are right. A way over a connector or an IC of unknown function is left alone, because it may belong to another bus. The check does not compare the switch's blocking voltage with the transceiver's bus fault rating.

**Fix.** 120 Ω behind a switch, a mechanical relay or a solder jumper. TI shows the ISOM8610 as a switchable CAN termination, so a semiconductor can work: if it must be one, compare its blocking voltage with the bus fault rating of the transceiver, subtract its on-resistance from the 120 Ω, and make sure that the bus can lose this termination. Then waive the finding with these numbers.

**References.** TCAN1042-Q1 data sheet, SLLSES9D, §7.1 (bus and differential voltage), §7 (receiver common mode), §10.2.2.1 (CAN Termination); ISOM8610 data sheet, SLLSFW0C, output characteristics and §8.2 (switchable CAN termination); Omron G3VM-61G/61VY data sheet, ratings; Panasonic AQY28xS data sheet, ratings and on-resistance; Diodes BSS138 data sheet, Rev. 25; KEMET EC2/EE2 relay data sheet, R7002 (contact resistance); ISO 11898-2:2016.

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
  warning    SER-3 #88c     CAN bus of U3: K3 switches the termination R4: a semiconductor there must block the bus fault voltage in both directions, and its on-resistance adds to the termination
                            part K3
                            related: net /CAN3_H, net /CAN3_L, part R4, part U3
                            fix: 120 Ω behind a switch, a mechanical relay or a solder jumper
  warning    SER-3 #b45     CAN bus of U1: Q1 switches the termination R1: a semiconductor there must block the bus fault voltage in both directions, and its on-resistance adds to the termination
                            part Q1
                            related: net /CAN1_H, net /CAN1_L, part R1, part U1
                            fix: 120 Ω behind a switch, a mechanical relay or a solder jumper
  warning    SER-3 #mke     CAN bus of U2: Q2 and Q3 switch the termination R2 and R3: a semiconductor there must block the bus fault voltage in both directions, and its on-resistance adds to the termination
                            part Q2, part Q3
                            related: net /CAN2_H, net /CAN2_L, part R2, part R3, part U2
                            fix: 120 Ω behind a switch, a mechanical relay or a solder jumper
```

<!-- berc:generated-end -->

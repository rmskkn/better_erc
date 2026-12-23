# `SER-13` CAN termination wrong for the node's place

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, project file: connectors.bus_end.

<!-- berc:facts-end -->

**Looks at.** The CANH and CANL lines of each transceiver, followed through chokes, fuses, ties and series resistors up to 47 Ω; what joins them; the place on the bus the project states for a connector on both lines (`connectors.REF.bus_end`).

**What it catches.** A CAN node that the project states as a bus end, with nothing from 100 to 130 Ω between the lines, fitted or selectable; or one stated as not an end (`bus_end = false`) with a fixed termination there. A single fixed resistance below 100 Ω, such as 60 Ω, on a bus that leaves the board is a suggestion: it stands for both ends in one place.

**Why it matters.** ISO 11898-2 wants exactly two 120 Ω terminations, one at each end of the line: about 60 Ω seen by every driver. A missing one leaves reflections; an extra one in the middle drops the load to 40 Ω, the differential dominant voltage drops and margins shrink, and with three or four "helpfully terminated" nodes the bus stops working. TI's TCAN1042 note: place terminations so two always exist, even when nodes are removed.

**Example.** A CAN adapter with a split termination of 2 × 60.4 Ω in 0603. A dominant bit puts only ~1 V on each half, but a wiring fault (CAN_H on a 24 V supply wire) drives the transceiver's short circuit current through them, and TI asks to size the termination's power rating for exactly that case: the board needs bigger resistors.

**How to check.** Search the ways from CANH to CANL: a resistor or two halves is a fixed termination, one behind a jumper, switch, relay, header or transistor is selectable and fits either place. Compare with the project's statement (`CFG-2`). The check is not run when no connector states `bus_end`; a bus whose connectors state nothing gets a note, not a finding. Resistors in parallel count together: two of 240 Ω at an end are one termination. A bus with no connector on both of its lines stays on the board: 60 Ω in one place and 120 Ω at each end are both right there, and neither is reported. In the middle of the bus everything up to `max_termination` (130 Ω) is a termination, also below 100 Ω. These limits and the 47 Ω of `max_series` are chosen values around the 120 Ω of the cable.

**Fix.** Switchable termination (relay, jumper, DIP switch) on nodes that can be anywhere; fixed termination only on nodes that are always at an end. Rate the resistors for the bus fault current.

**References.** TCAN1042H §10.2.2.1 (CAN Termination), §9.3.6 (short-circuit current and termination power rating); SLOA101 §5; ISO 11898-2:2016.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-13"]`, or for one run with `--set SER-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-13.min_termination` | 100 ohm | the least resistance between CANH and CANL that counts as a termination |
| `SER-13.max_termination` | 130 ohm | the largest resistance between CANH and CANL that counts as a termination |
| `SER-13.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-13` reports on it.

### `ser-13_can_termination_place`

<div class="berc-sheet" markdown>
![The test schematic ser-13_can_termination_place](../../assets/schematics/ser-13_can_termination_place.svg#only-light){ width="4012" }
![The test schematic ser-13_can_termination_place](../../assets/schematics/ser-13_can_termination_place-dark.svg#only-dark){ width="4012" }
</div>

```text
  warning    SER-13 #9qr    CAN bus of U1 on J1: this board ends the bus, but no termination joins its lines
                            part J1, part U1
                            related: net /CAN1_H, net /CAN1_L
                            J1 ends the bus = true (project ser-13_can_termination_place.berc.toml connectors.J1.bus_end)
                            fix: 120 Ω from CANH to CANL (or 2 × 60 Ω with 4.7 nF to ground), switchable if the node can sit anywhere on the bus
  warning    SER-13 #fz9    CAN bus of U4 on J4: this board sits in the middle of the bus, but R4 always terminates it with 120 Ω: a third termination lowers the dominant level at every node
                            part J4, part R4, part U4
                            related: net /CAN4_H, net /CAN4_L
                            J4 ends the bus = false (project ser-13_can_termination_place.berc.toml connectors.J4.bus_end)
                            fix: leave the termination to the two ends of the bus, or put it behind a jumper, a switch or a relay
  warning    SER-13 #vkh    CAN bus of U5 on J5: this board sits in the middle of the bus, but R5 and R6 always terminate it with 120.8 Ω: a third termination lowers the dominant level at every node
                            part J5, part R5, part R6, part U5
                            related: net /CAN5_H, net /CAN5_L
                            J5 ends the bus = false (project ser-13_can_termination_place.berc.toml connectors.J5.bus_end)
                            fix: leave the termination to the two ends of the bus, or put it behind a jumper, a switch or a relay
  warning    SER-13 #ytv    CAN bus of U9 on J9: this board sits in the middle of the bus, but R11 always terminates it with 60 Ω: a third termination lowers the dominant level at every node
                            part J9, part R11, part U9
                            related: net /CAN9_H, net /CAN9_L
                            J9 ends the bus = false (project ser-13_can_termination_place.berc.toml connectors.J9.bus_end)
                            fix: leave the termination to the two ends of the bus, or put it behind a jumper, a switch or a relay
  suggestion SER-13 #hah    CAN bus of U11 leaves the board on J11, but R13 puts both of its terminations here (60 Ω): the far end of the cable reflects, and a termination there would be a third
                            part J11, part R13, part U11
                            related: net /CAN11_H, net /CAN11_L
                            J11 ends the bus = true (project ser-13_can_termination_place.berc.toml connectors.J11.bus_end)
                            fix: 120 Ω here and 120 Ω at the other end of the bus
```

<!-- berc:generated-end -->

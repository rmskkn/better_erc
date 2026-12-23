# `SER-23` RS-485 or CAN node without a proper ground reference

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-5 |

**Missing:** a ground tied straight at both ends.

**Data it needs:** graph, part classes, values, rails, signal following. **Folds in:** [`CONN-4`](../conn/conn-4.md).

<!-- berc:facts-end -->

**Looks at.** CAN and RS-485 transceivers, the ground on their bus side, the isolation barriers of the board, and what the contacts of each connector on the bus lead to, directly or through up to 1 kΩ.

**What it catches.** An RS-485 or CAN node without isolation whose bus connectors carry no ground, and an isolated node whose connector carries the ground of the logic side instead of the one of the bus side.

**Why it matters.** The transceivers are differential, but only within a common-mode range (RS-485 −7 to +12 V, CAN roughly −2 to +7 V for classic parts). Remote nodes powered from different parts of an installation can sit volts apart; without a ground wire the common mode drifts out of range, with a hard ground wire the potential difference drives current through the cable shield and signal ground. TI's guide shows both pitfalls and recommends a resistor-separated ground (100 Ω) or, better, an isolated node.

**Example.** A non-isolated RS-485 node has pin 5 of its DE-9 tied to the board's GND, and that GND is tied to protective earth at the other end too: the cable closes a ground loop. An isolated CAN adapter avoids it: an ADM3050E (5.7 kV rms signal isolation) with an isolated DC-DC for the bus side, the DE-9 ground pins (3, 6) on the isolated ground only, the shell joined to that ground through 1 nF or a solder jumper, and a Y-rated capacitor across the barrier for EMC.

**How to check.** For each bus, find the ground on the transceiver's bus side and the connectors that carry both lines. Without isolation, one contact of one of them has to lead to that ground, directly or through a resistor, a bead or a switch. A shield on the chassis does not count. An isolated bus side without any ground wire is allowed. A ground tied straight to the bus is not reported: whether the other side is grounded too, which closes the loop, is outside the netlist. The largest resistance to the ground, 1 kΩ (`max_ground_resistance`), is a chosen value.

**Fix.** An isolated transceiver with an isolated supply (best); otherwise a ground wire through a ~100 Ω resistor, and a shield to chassis at one end.

**References.** SLLA272 §11 (Grounding and Isolation, Figure 11-1); ADM3050E features and "Applications Information"; SLLA070 §2.2.5 (−7 V to 12 V); SLLA337 §2 (ground shift); SLOA101 §5.1.3 (common-mode range).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-23"]`, or for one run with `--set SER-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-23.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |
| `SER-23.max_ground_resistance` | 1000 ohm | the largest resistance between a contact and the ground of the transceiver that still counts as a ground of the bus |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-23` reports on it.

### `ser-23_bus_ground`

<div class="berc-sheet" markdown>
![The test schematic ser-23_bus_ground](../../assets/schematics/ser-23_bus_ground.svg#only-light){ width="3762" }
![The test schematic ser-23_bus_ground](../../assets/schematics/ser-23_bus_ground-dark.svg#only-dark){ width="3762" }
</div>

```text
  warning    SER-23 #3wf    CAN bus of U1 on J1: J1 has no contact to GND, and the node is not isolated: a difference between the grounds of the nodes adds to the common-mode voltage of the transceiver (also CONN-4)
                            part J1
                            related: net /CAN1_H, net /CAN1_L, net GND, part U1
                            max_ground_resistance = 1 kΩ (derived SER-23 default)
                            fix: a contact for GND, through about 100 Ω where the other nodes are grounded too, or an isolated transceiver with an isolated supply
  warning    SER-23 #rxa    RS-485 bus of U3 on J3: J3 has no contact to GND, and the node is not isolated: a difference between the grounds of the nodes adds to the common-mode voltage of the transceiver (also CONN-4)
                            part J3
                            related: net /RS3_A, net /RS3_B, net GND, part U3
                            max_ground_resistance = 1 kΩ (derived SER-23 default)
                            fix: a contact for GND, through about 100 Ω where the other nodes are grounded too, or an isolated transceiver with an isolated supply
  warning    SER-23 #77w    CAN bus of U5 on J5: J5 carries GND, which the isolation keeps apart from GND_ISO1, the ground of the bus side
                            part J5
                            related: net /CAN5_H, net /CAN5_L, net GND, net GND_ISO1, part U5
                            max_ground_resistance = 1 kΩ (derived SER-23 default)
                            fix: GND_ISO1 on the ground contact of J5
```

SER-23 also fires on the test schematics of other checks: `conn-4_no_ground`, `drv-7_filter_inductors`, `lvl-14_channel_directions`, `pas-15_capacitors_that_reverse`.

<!-- berc:generated-end -->

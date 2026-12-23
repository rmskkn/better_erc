# `SER-25` CAN or RS-485 termination absent without power

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| info | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The lines of each CAN and RS-485 transceiver on a connector, the relays on every way from one line to the other over 100 to 130 Ω, the contact each relay uses there, and whether it latches.

**What it catches.** A termination on the open contact of a relay that does not latch. It is absent while the board has no power, also when the firmware closes the relay right after the start.

**Why it matters.** A CAN or RS-485 bus needs its two terminations whenever the other nodes talk. When the board at an end is off, in reset or not started yet, its relay is open, the cable has one termination left, and the open end reflects. The other nodes then see errors that go away when this board starts. It is only a hint, because many systems switch all nodes on together.

**Example.** A gateway at the end of a CAN bus closes its termination with a non-latching signal relay from its MCU. During a firmware update the relay drops out, and the drives on the same bus lose frames. The latching version of the same relay (KEMET EC2: S for one coil, T for two) keeps the termination.

**How to check.** The contact comes from the pins on the way: named `NO` or `NC`, or numbered as in EN 50005 beside a coil `A1`, `A2` (11-14 and 13-14 open, 11-12 closed without power). A relay with one kind of contact may say it in its text (`SPST-NO`, normally closed, 1 Form B). Latching comes from the description, keywords and value: latching or bistable, or non-latching, monostable or single-side stable. Where the schematic does not say one of them, the message names it, and nothing is guessed.

Quiet are a latching relay, a normally closed contact, a switch, a jumper, a bus that stays on the board, and a node with `bus_end = false`, whose relay stays open. A MOSFET, an analog switch or a photorelay is in `SER-3`, which gives this reason too. A transceiver with the termination inside is not reported, though the THVD1424 also opens its termination without power.

**Fix.** Where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper. A normally closed contact terminates by default, so the firmware must open it on a node in the middle. Else state in the documentation that the bus needs this board on.

**References.** KEMET EC2/EE2 relay data sheet, R7002 (non-latch, single coil latch and double coil latch types); THVD1424 data sheet, SLLSFQ4A, §8.4.1 (termination off when the device has no power); TI SLLA272D, *The RS-485 Design Guide*, §6 (Bus Termination and Stub Length); ISO 11898-2:2016.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-25"]`, or for one run with `--set SER-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-25.min_termination` | 100 ohm | the least resistance between the two lines that counts as a termination |
| `SER-25.max_termination` | 130 ohm | the largest resistance between the two lines that counts as a termination |
| `SER-25.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-25` reports on it.

### `ser-25_termination_without_power`

<div class="berc-sheet" markdown>
![The test schematic ser-25_termination_without_power](../../assets/schematics/ser-25_termination_without_power.svg#only-light){ width="3192" }
![The test schematic ser-25_termination_without_power](../../assets/schematics/ser-25_termination_without_power-dark.svg#only-dark){ width="3192" }
</div>

```text
  info       SER-25 #k63    CAN bus of U1 on J1: K1 switches the termination R1 with its open contact: the termination is absent until the board has power
                            part K1
                            related: net /CAN1_H, net /CAN1_L, part J1, part R1, part U1
                            fix: where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper
  info       SER-25 #c5d    CAN bus of U4 on J4: K4 switches the termination R4, and the schematic does not say which contact of K4 it uses and whether K4 latches: with an open contact that does not latch, the termination is absent until the board has power
                            part K4
                            related: net /CAN4_H, net /CAN4_L, part J4, part R4, part U4
                            fix: where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper
  info       SER-25 #jvk    CAN bus of U5 on J5: K5 switches the termination R5, and the schematic does not say which contact of K5 it uses: with an open contact that does not latch, the termination is absent until the board has power
                            part K5
                            related: net /CAN5_H, net /CAN5_L, part J5, part R5, part U5
                            fix: where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper
  info       SER-25 #qcv    RS-485 bus of U6 on J6: K6 switches the termination R6 with its open contact: the termination is absent until the board has power
                            part K6
                            related: net /RS6_A, net /RS6_B, part J6, part R6, part U6
                            fix: where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper
  info       SER-25 #sbz    CAN bus of U8 on J8: K8 switches the termination R8, and the schematic does not say whether K8 latches: with an open contact that does not latch, the termination is absent until the board has power
                            part K8
                            related: net /CAN8_H, net /CAN8_L, part J8, part R8, part U8
                            fix: where the bus must work while this board is off: a latching relay, the normally closed contact, a DIP switch or a solder jumper
```

SER-25 also fires on the test schematics of other checks: `ser-3_can_termination_switch`, `ser-9_rs485_termination`.

<!-- berc:generated-end -->

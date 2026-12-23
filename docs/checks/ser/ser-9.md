# `SER-9` RS-485 bus without termination at both ends

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The A and B lines of each RS-485 transceiver (for a full-duplex part, the receiver pair), followed through chokes, fuses, ties and series resistors up to 47 Ω; what joins them; the place on the bus the project states for a connector on both lines (`connectors.REF.bus_end`).

**What it catches.** A board that the project states as a bus end, with nothing from 100 to 130 Ω between A and B. One resistor, two halves with or without a centre capacitor, and a termination behind a jumper, switch, relay, header or transistor all count, and so does a transceiver with a termination pin of its own. A resistor that is not fitted does not count; the message names it.

On a node that the project states in the middle of the bus (`bus_end = false`), a fixed termination is a warning, as `SER-13` gives it for CAN.

Two suggestions follow the rule of CAN (`SER-13`), on a bus that leaves the board on a connector: a fixed 120 Ω while the project does not state `bus_end`, and one resistor of about 60 Ω that stands for both terminations.

**Why it matters.** RS-485 runs on twisted pair of about 120 Ω; an unterminated end reflects each edge back. At 9600 baud over a few metres it hardly matters, but at hundreds of kbit/s or over 100 m the reflections cross the ±200 mV threshold and corrupt bits. A driver has to give 1.5 V into 54 Ω, about two terminations in parallel. A third one brings the load to 40 Ω and lowers the voltage at every receiver. Termination also sets the idle differential voltage together with failsafe biasing (`SER-10`).

**Example.** A Modbus RTU sensor board with a THVD1450 at 115 200 baud on 300 m of cable, the last device on the line, with no termination footprint: the installer adds a resistor in the terminal block, or the link runs with errors on hot days.

**How to check.** Find the RS-485 transceivers by their pins (`A` and `B`, with `DE` and `RE` where the description does not say RS-485) and search the ways from A to B. A bus whose connectors do not state `bus_end` gets a note, and a suggestion when its termination is fixed. `bus_end = true` with a fixed 120 Ω is right, and with `bus_end = false` it is a warning. A termination behind a switch, a relay or a jumper and one inside the transceiver fit any place. Resistors in parallel count together: two of 240 Ω are one termination. Its limits (`min_termination` 100 Ω, `max_termination` 130 Ω) and the 47 Ω of `max_series` are chosen values around the 120 Ω of the cable.

**Fix.** On a bus that leaves the board: 120 Ω from A to B behind a switch, a mechanical relay or a solder jumper, so the node fits any place. A fixed 120 Ω is right only on a board that is always at an end: state it with `bus_end = true`. A MOSFET, an analog switch or a photorelay is no good switch here (`SER-3`). Size the resistor for a driver short (RS-485 drivers deliver up to ~250 mA into a short).

**References.** SLLA272 §4 (Signal Levels, 1.5 V across 54 Ω), §6 (Bus Termination and Stub Length, Figure 6-1); SLLA070 §4 (termination techniques), §2.2.5 (250 mA short-circuit limit); TIA-485-A; Wikipedia, RS-485.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-9"]`, or for one run with `--set SER-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-9.min_termination` | 100 ohm | the least resistance between A and B that counts as a termination |
| `SER-9.max_termination` | 130 ohm | the largest resistance between A and B that counts as a termination |
| `SER-9.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-9` reports on it.

### `ser-9_rs485_termination`

<div class="berc-sheet" markdown>
![The test schematic ser-9_rs485_termination](../../assets/schematics/ser-9_rs485_termination.svg#only-light){ width="3942" }
![The test schematic ser-9_rs485_termination](../../assets/schematics/ser-9_rs485_termination-dark.svg#only-dark){ width="3942" }
</div>

```text
  error      SER-9 #1ts     RS-485 bus of U1 on J1: this board ends the bus, but no termination joins its lines
                            part J1, part U1
                            related: net /RS1_A, net /RS1_B
                            J1 ends the bus = true (project ser-9_rs485_termination.berc.toml connectors.J1.bus_end)
                            fix: 120 Ω from A to B at the connector, behind a switch, a mechanical relay or a solder jumper if the board can sit anywhere on the bus
  error      SER-9 #d6y     RS-485 bus of U5 on J5: this board ends the bus, but no termination joins its lines; R5 between the lines is not fitted
                            part J5, part U5
                            related: net /RS5_A, net /RS5_B, part R5
                            J5 ends the bus = true (project ser-9_rs485_termination.berc.toml connectors.J5.bus_end)
                            fix: 120 Ω from A to B at the connector, behind a switch, a mechanical relay or a solder jumper if the board can sit anywhere on the bus
  warning    SER-9 #d9c     RS-485 bus of U14 on J14: this board sits in the middle of the bus, but R141 always terminates it with 120 Ω: a third termination lowers the differential voltage of every driver
                            part J14, part R141, part U14
                            related: net /RS14_A, net /RS14_B
                            J14 ends the bus = false (project ser-9_rs485_termination.berc.toml connectors.J14.bus_end)
                            fix: leave the termination to the two ends of the bus, or put it behind a switch, a mechanical relay or a solder jumper
  suggestion SER-9 #xnj     RS-485 bus of U10 leaves the board on J10, and R101 always terminates it with 120 Ω: that is right only at an end of the bus
                            part J10, part R101, part U10
                            related: net /RS10_A, net /RS10_B
                            fix: 120 Ω behind a switch, a mechanical relay or a solder jumper; on a board that always ends the bus, set `connectors.J10.bus_end = true`
  suggestion SER-9 #c5r     RS-485 bus of U11 leaves the board on J11, but R111 puts both of its terminations here (60 Ω): the far end of the cable reflects, and a termination there would be a third
                            part J11, part R111, part U11
                            related: net /RS11_A, net /RS11_B
                            fix: 120 Ω behind a switch, a mechanical relay or a solder jumper
```

SER-9 also fires on the test schematics of other checks: `rate-20_termination_fault`, `ser-10_rs485_idle_bias`, `ser-23_bus_ground`.

<!-- berc:generated-end -->

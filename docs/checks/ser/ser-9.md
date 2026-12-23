# `SER-9` RS-485 bus without termination at both ends

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, project file: connectors.bus_end.

<!-- berc:facts-end -->

**Looks at.** The A and B lines of each RS-485 transceiver (for a full-duplex part, the receiver pair), followed through chokes, fuses, ties and series resistors up to 47 Ω; what joins them; the place on the bus the project states for a connector on both lines (`connectors.REF.bus_end`).

**What it catches.** A board that the project states as a bus end, with nothing from 100 to 130 Ω between A and B. One resistor, two halves with or without a centre capacitor, and a termination behind a jumper, switch, relay, header or transistor all count, and so does a transceiver with a termination pin of its own. A resistor that is not fitted does not count; the message names it.

**Why it matters.** RS-485 runs on twisted pair of about 120 Ω; an unterminated end reflects each edge back. At 9600 baud over a few metres it hardly matters, but at hundreds of kbit/s or over 100 m the reflections cross the ±200 mV threshold and corrupt bits. Termination also sets the idle differential voltage together with failsafe biasing (`SER-10`).

**Example.** A Modbus RTU sensor board with a THVD1450 at 115 200 baud on 300 m of cable, the last device on the line, with no termination footprint: the installer adds a resistor in the terminal block, or the link runs with errors on hot days.

**How to check.** Find the RS-485 transceivers by their pins (`A` and `B`, with `DE` and `RE` where the description does not say RS-485) and search the ways from A to B. The check is not run when no connector states `bus_end`. A bus whose connectors state nothing gets a note, not a finding, and `bus_end = false` is quiet. Resistors in parallel count together: two of 240 Ω are one termination. Its limits (`min_termination` 100 Ω, `max_termination` 130 Ω) and the 47 Ω of `max_series` are chosen values around the 120 Ω of the cable.

**Fix.** A 120 Ω across A-B at the node, switchable (jumper, DIP switch) if the board can sit anywhere on the bus. Size the resistor for a driver short (RS-485 drivers deliver up to ~250 mA into a short).

**References.** SLLA272 §6 (Bus Termination and Stub Length, Figure 6-1); SLLA070 §4 (termination techniques), §2.2.5 (250 mA short-circuit limit); TIA-485-A; Wikipedia, RS-485.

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
![The test schematic ser-9_rs485_termination](../../assets/schematics/ser-9_rs485_termination.svg#only-light){ width="3858" }
![The test schematic ser-9_rs485_termination](../../assets/schematics/ser-9_rs485_termination-dark.svg#only-dark){ width="3858" }
</div>

```text
  error      SER-9 #1ts     RS-485 bus of U1 on J1: this board ends the bus, but no termination joins its lines
                            part J1, part U1
                            related: net /RS1_A, net /RS1_B
                            J1 ends the bus = true (project ser-9_rs485_termination.berc.toml connectors.J1.bus_end)
                            fix: 120 Ω from A to B at the connector, behind a jumper or a switch if the board can sit anywhere on the bus
  error      SER-9 #d6y     RS-485 bus of U5 on J5: this board ends the bus, but no termination joins its lines; R5 between the lines is not fitted
                            part J5, part U5
                            related: net /RS5_A, net /RS5_B, part R5
                            J5 ends the bus = true (project ser-9_rs485_termination.berc.toml connectors.J5.bus_end)
                            fix: 120 Ω from A to B at the connector, behind a jumper or a switch if the board can sit anywhere on the bus
```

<!-- berc:generated-end -->

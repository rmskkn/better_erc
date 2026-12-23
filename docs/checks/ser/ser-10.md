# `SER-10` RS-485 without fail-safe biasing

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The A and B lines of each RS-485 transceiver (for a full-duplex part, the receiver pair), the receiver threshold in the part data, the resistors from the lines to rails and grounds, and the termination on the board.

**What it catches.** A bus on a transceiver whose receiver may read low at 0 V between A and B, with no resistor from A to a rail and from B to ground, with the two the wrong way round, or with a pair too weak to hold the threshold across the termination on the board. A resistor that is not fitted does not count; the message names it.

**Why it matters.** When no driver is active, the terminated bus sits at 0 V differential: inside the ±200 mV undefined window of a classic receiver. The receiver output then follows noise, and the UART sees start bits and framing errors between every message. Modern transceivers shift their threshold to fail safe (output high on an idle, open or shorted bus), but their noise margin is small, and older parts (SN75176B, MAX485 class) have none.

**Example.** An SN75176B on a 5 V bus with 120 Ω at both ends: its datasheet's own design procedure adds external failsafe biasing for +200 mV. SLLA272 works the numbers: with 4.75 V minimum supply, 250 mV target and 120 Ω line, two 523 Ω bias resistors at one end.

**How to check.** better_erc (`erc_checks/src/ser/ser_10.rs`) reads `receiver_threshold` from the [part data](../../part-database.md) (`CFG-5`): the voltage between A and B above which the receiver certainly reads high. Below 0 V the receiver is fail-safe on an idle bus, and the check is quiet; it is also quiet on a transceiver without this figure. The bias pair is searched on the lines behind chokes, fuses and small series resistors. A bias behind a jumper, a switch, a transistor or a controller's pin is not judged. With a termination on the board, the pair must leave at least the threshold across it at the rail's highest voltage; a termination at the other end halves the voltage and is not counted. If another node of the bus has the bias pair, waive the finding. A termination behind a capacitor takes no current from the bias and does not count.

**Fix.** Use a transceiver with built-in failsafe (THVD1450, SN65HVD72 class), or add the bias pair at one node only; its value per SLLA272 equation 2 or SLYT324.

**References.** SLLA272 §7 (Failsafe, equation 2, Figure 7-1); SLLA070 §3 (Failsafe Operation); SLYT324; SN75176B §7.2.2; THVD1450 §10.2.1.4 (Receiver Failsafe).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-10"]`, or for one run with `--set SER-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-10.min_termination` | 100 ohm | the least resistance between A and B that counts as a termination |
| `SER-10.max_termination` | 130 ohm | the largest resistance between A and B that counts as a termination |
| `SER-10.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-10` reports on it.

### `ser-10_rs485_idle_bias`

<div class="berc-sheet" markdown>
![The test schematic ser-10_rs485_idle_bias](../../assets/schematics/ser-10_rs485_idle_bias.svg#only-light){ width="3838" }
![The test schematic ser-10_rs485_idle_bias](../../assets/schematics/ser-10_rs485_idle_bias-dark.svg#only-dark){ width="3838" }
</div>

```text
  warning    SER-10 #vh4    RS-485 bus of U1: no resistors on this board pull A up and B down; on an idle bus its receiver output is undefined
                            part U1
                            related: net /RS1_A, net /RS1_B
                            U1 certainly reads high above = 200 mV (partdb builtin:ti/sn75176b.toml SN75176B)
                            fix: a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground
  warning    SER-10 #db5    RS-485 bus of U3: R32 pulls A down and R31 pulls B up; A needs a pull-up and B a pull-down; on an idle bus its receiver output is undefined
                            part U3
                            related: net /RS3_A, net /RS3_B, part R31, part R32
                            U3 certainly reads high above = 200 mV (partdb builtin:ti/sn75176b.toml SN75176B)
                            fix: a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground
  warning    SER-10 #vdb    RS-485 bus of U4: R41 and R42 hold A only 29.821 mV above B across the 120 Ω termination, where 200 mV is needed; on an idle bus its receiver output is undefined
                            part U4
                            related: net +5V, net /RS4_A, net /RS4_B, part R41, part R42
                            U4 certainly reads high above = 200 mV (partdb builtin:ti/sn75176b.toml SN75176B)
                            +5V = 5 V (derived voltage from the net name)
                            fix: a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground
  warning    SER-10 #7bj    RS-485 bus of U6: R61 pulls A up; A needs a pull-up and B a pull-down; on an idle bus its receiver output is undefined
                            part U6
                            related: net /RS6_A, net /RS6_B, part R61
                            U6 certainly reads high above = 200 mV (partdb builtin:ti/sn75176b.toml SN75176B)
                            fix: a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground
  warning    SER-10 #jkm    RS-485 bus of U8: R83 and R84 hold A only 29.821 mV above B across the 120 Ω termination, where 200 mV is needed; on an idle bus its receiver output is undefined
                            part U8
                            related: net +5V, net /RS8_A, net /RS8_B, part R83, part R84
                            U8 certainly reads high above = 200 mV (partdb builtin:ti/sn75176b.toml SN75176B)
                            +5V = 5 V (derived voltage from the net name)
                            fix: a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground
```

SER-10 also fires on the test schematics of other checks: `ser-24_unit_loads`.

<!-- berc:generated-end -->

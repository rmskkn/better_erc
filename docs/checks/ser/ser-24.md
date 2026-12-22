# `SER-24` RS-485 unit-load budget exceeded

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, part data, project file: connectors.bus_nodes.

<!-- berc:facts-end -->

**Looks at.** The RS-485 transceivers of each bus and their unit load (`unit_load` in the [part database](../../part-database.md)); the resistors on this board from the A and B lines to a rail or ground; the node count the project states for the connector (`connectors.REF.bus_nodes`).

**What it catches.** An RS-485 bus whose nodes and bias network together load the driver beyond 32 unit loads.

**Why it matters.** TIA-485-A sizes its drivers to deliver at least 1.5 V differential into 54 Ω: two 120 Ω terminations in parallel with 32 unit loads (one UL is about 12 kΩ). Every node adds its receiver's load (1, 1/2, 1/4 or 1/8 UL), and failsafe bias resistors add up to 20 UL. Past the budget the differential voltage at the far end drops below the receivers' threshold plus noise.

**Example.** 64 nodes with 1/8 UL transceivers (THVD1450) look comfortable at 8 UL, but the 523 Ω bias pair of `SER-10` costs up to 20 UL: SLLA272 gets N = (32 − 20) / UL, so 96 devices at 1/8 UL instead of 256. Mixing in old full-UL nodes (SN75176B) eats the rest.

**How to check.** Add the unit loads of the transceivers on this board, the same load for every other node, and the bias resistors of this board: each line's resistors to a rail or ground, at 10.6 kΩ for one unit load (19 V over 1.8 mA, the slope of the standard's input current from −7 V to 12 V), the more loaded line counting. The sum is compared with 32. That the other nodes have a transceiver like the lightest on this board is an assumption, so the finding is an estimate. A bias behind a switch or jumper is not counted, nor is one on another board. The check is not run when no connector states `bus_nodes`; a bus whose connectors state nothing gets a note, not a finding.

**Fix.** Fewer UL per node (1/8-UL transceivers), weaker or single bias networks, or a repeater to split the bus.

**References.** SLLA272 §8 (Bus Loading, equation 3); SLLA070 §2.2.3 (1.5 V minimum VOD into 2 × 27 Ω); THVD1450 §10.2.1.3 (Bus Loading); TIA-485-A.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-24"]`, or for one run with `--set SER-24.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-24.budget` | 32 UL | the unit loads a driver on the bus must drive |
| `SER-24.unit_load` | 10556 ohm | the resistance to a rail or ground that loads a line as one unit load: 19 V over 1.8 mA, the slope of the standard's input current from -7 V to 12 V |
| `SER-24.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-24` reports on it.

### `ser-24_unit_loads`

<div class="berc-sheet" markdown>
![The test schematic ser-24_unit_loads](../../assets/schematics/ser-24_unit_loads.svg#only-light){ width="3980" }
![The test schematic ser-24_unit_loads](../../assets/schematics/ser-24_unit_loads-dark.svg#only-dark){ width="3980" }
</div>

```text
  warning    SER-24 #073    RS-485 bus of U1 on J1: 40 UL for 40 nodes make 40 UL, over the 32 UL a driver must drive (estimate)
                            part J1, part U1
                            related: net /RS1_A, net /RS1_B
                            J1 bus nodes = 40 (project ser-24_unit_loads.berc.toml connectors.J1.bus_nodes)
                            U1 unit load = 1 (partdb builtin:ti/sn75176b.toml SN75176B)
                            unit load of another node = 1 (assumed the other nodes have a transceiver like the lightest on this board)
                            fix: transceivers of a lower unit load, a weaker bias or one at a single node of the bus, or a repeater that splits the bus
                            input in1:a5c477e83f8774b2
  warning    SER-24 #4n9    RS-485 bus of U2 on J2: 16 UL for 128 nodes and 20.184 UL for the bias R22 make 36.184 UL, over the 32 UL a driver must drive (estimate)
                            part J2, part U2
                            related: net /RS2_A, net /RS2_B, part R22
                            J2 bus nodes = 128 (project ser-24_unit_loads.berc.toml connectors.J2.bus_nodes)
                            U2 unit load = 0.125 (partdb builtin:ti/thvd1450.toml THVD1450)
                            unit load of another node = 0.125 (assumed the other nodes have a transceiver like the lightest on this board)
                            fix: transceivers of a lower unit load, a weaker bias or one at a single node of the bus, or a repeater that splits the bus
                            input in1:88597c453b45e5bb
  warning    SER-24 #agy    RS-485 bus of U7 on J7: 33.3 UL for 100 nodes make 33.3 UL, over the 32 UL a driver must drive (estimate)
                            part J7, part U7
                            related: net /RS7_A, net /RS7_B
                            J7 bus nodes = 100 (project ser-24_unit_loads.berc.toml connectors.J7.bus_nodes)
                            U7 unit load = 0.333 (partdb builtin:ti/sn65hvd72.toml SN65HVD72)
                            unit load of another node = 0.333 (assumed the other nodes have a transceiver like the lightest on this board)
                            fix: transceivers of a lower unit load, a weaker bias or one at a single node of the bus, or a repeater that splits the bus
                            input in1:7d8fafa2842c1cf6
```

<!-- berc:generated-end -->

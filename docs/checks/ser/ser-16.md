# `SER-16` CAN FD data rate above the transceiver's class

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2 |

**Data it needs:** graph, part classes, values, rails, signal following, part data, project file: nets.speed.

<!-- berc:facts-end -->

**Looks at.** The speed the project states for a net of a CAN transceiver, its bus lines, TXD or RXD (`speed` in `[nets."NAME"]`), and the highest bit rate its datasheet specifies it for (`data_rate_max` in the [part database](../../part-database.md)).

**What it catches.** A transceiver whose rated data rate is below the CAN FD data phase rate of the project: a classic 1 Mbit/s part on an FD bus, or a 2 Mbit/s FD part on a 5 Mbit/s bus.

**Why it matters.** The data phase of CAN FD needs short, symmetrical loop delays and tight bit symmetry; a transceiver specified only for 1 Mbit/s has neither. Frames with fast data phases fail CRC intermittently, depending on cable length and temperature, and the arbitration phase (still at 500 kbit/s or 1 Mbit/s) keeps working, so the bus looks healthy.

**Example.** The TCAN1042 family: all variants are specified for 2 Mbit/s CAN FD, only the "G" variants (TCAN1042HG, TCAN1042HGV) for 5 Mbit/s; an SN65HVD230 is designed for up to 1 Mbit/s. The MPN suffix decides, so a BOM substitution can silently downgrade the bus. The ADM3050E is rated to 12 Mbit/s.

**How to check.** State the data phase rate of the bus on one of its nets, such as `speed = "5 Mbit/s"` on `CAN_H`. The highest speed stated on the transceiver's nets is compared with the rate in the part data, which the full part number selects. The check is not run when no net has a speed; a transceiver whose nets have none, or without the figure in the data, is not judged.

**Fix.** A transceiver rated for the data phase rate (the "G" variant, or a part specified at 5 or 8 Mbit/s), and lock the suffix in the BOM.

**References.** TCAN1042H features and description (2 Mbit/s, "G" 5 Mbit/s); SN65HVD230 features (up to 1 Mbit/s); ADM3050E features (12 Mbit/s); Wikipedia, CAN FD "CAN Transceiver".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."SER-16"]`, or for one run with `--set SER-16.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `SER-16.max_series` | 47 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only SER-16` reports on it.

### `ser-16_can_fd_data_rate`

<div class="berc-sheet" markdown>
![The test schematic ser-16_can_fd_data_rate](../../assets/schematics/ser-16_can_fd_data_rate.svg#only-light){ width="3453" }
![The test schematic ser-16_can_fd_data_rate](../../assets/schematics/ser-16_can_fd_data_rate-dark.svg#only-dark){ width="3453" }
</div>

```text
  warning    SER-16 #1zj    CAN transceiver U1 is specified up to 1 Mbit/s, but /CAN1_H runs at 5 Mbit/s: bit symmetry and loop delay are not guaranteed at that rate
                            part U1
                            related: net /CAN1_H
                            /CAN1_H speed = 5 Mbit/s (project ser-16_can_fd_data_rate.berc.toml nets."/CAN1_H".speed)
                            U1 data rate = 1 Mbit/s (partdb builtin:ti/sn65hvd230.toml SN65HVD230)
                            fix: a transceiver specified for the data rate of the bus, with its full part number in the BOM
                            input in1:d27cddf8eb6af833
  warning    SER-16 #w38    CAN transceiver U2 is specified up to 2 Mbit/s, but /CAN2_H runs at 5 Mbit/s: bit symmetry and loop delay are not guaranteed at that rate
                            part U2
                            related: net /CAN2_H
                            /CAN2_H speed = 5 Mbit/s (project ser-16_can_fd_data_rate.berc.toml nets."/CAN2_H".speed)
                            U2 data rate = 2 Mbit/s (partdb builtin:ti/tcan1042-q1.toml TCAN1042-Q1)
                            fix: a transceiver specified for the data rate of the bus, with its full part number in the BOM
                            input in1:b099179221692242
  warning    SER-16 #q64    CAN transceiver U5 is specified up to 2 Mbit/s, but /CAN5_TX runs at 5 Mbit/s: bit symmetry and loop delay are not guaranteed at that rate
                            part U5
                            related: net /CAN5_TX
                            /CAN5_TX speed = 5 Mbit/s (project ser-16_can_fd_data_rate.berc.toml nets."/CAN5_TX".speed)
                            U5 data rate = 2 Mbit/s (partdb builtin:ti/tcan1042-q1.toml TCAN1042-Q1)
                            fix: a transceiver specified for the data rate of the bus, with its full part number in the BOM
                            input in1:90ed3170d591f605
```

<!-- berc:generated-end -->

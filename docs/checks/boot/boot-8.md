# `BOOT-8` Part strapped for a configuration that assumes a controller

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Strap pins that the [part data](../../part-database.md) marks with `host_config`, and the level each is read at: the resistors on the board, else the part's own pull.

**What it catches.** A part whose straps select "configured by a controller" (SMBus or I2C configuration, register load), so it does nothing useful until that controller runs.

**What it leaves out.** A part whose straps are not in the part data, and a strap that another part drives. Whether the controller starts first and always works is for the designer to judge.

**Why it matters.** In host-configured mode the defaults are often empty. The USB251xB in SMBus mode disables its straps, waits indefinitely for the code load and attaches only after it (USB251xB Table 5-1, §5.3); its registers reset to their defaults, in most cases 00h (§5.5.1). That is fine while the controller always starts first and always works, and wrong for any recovery path (`BOOT-6`).

**Example.** A USB2514B hub is strapped CFG_SEL[1:0] = 01 (SMBus). It powers up with every register at zero, so firmware cannot use the hub's PID to detect the board variant, and the MCU's ROM bootloader behind the hub cannot reach the host.

**How to check.** Read every strap of the mode; when all of them are at its level, the part waits. A strap between two resistors reads high from `high_min` of the rail and low up to `low_max`. The 70 % and 30 % are chosen: the usual limits of a CMOS input. The finding names the MCU, SoC or FPGA on the bus, or says that there is none.

**Fix.** A standalone default mode with straps or an EEPROM, if the part must work without the controller; otherwise document the dependency.

**References.** USB251xB Table 5-1, §5.3, §5.5.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOOT-8"]`, or for one run with `--set BOOT-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOOT-8.high_min` | 0.7 | the share of the rail from which a strap divided between two resistors reads high |
| `BOOT-8.low_max` | 0.3 | the share of the rail up to which a strap divided between two resistors reads low |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-8` reports on it.

### `boot-8_waiting_hubs`

<div class="berc-sheet" markdown>
![The test schematic boot-8_waiting_hubs](../../assets/schematics/boot-8_waiting_hubs.svg#only-light){ width="4461" }
![The test schematic boot-8_waiting_hubs](../../assets/schematics/boot-8_waiting_hubs-dark.svg#only-dark){ width="4461" }
</div>

```text
  warning    BOOT-8 #jbv    U1 is strapped to wait for a controller, with U1.5 (SMBUSz/SS_SUSPEND) low by R11, U1.6 (SCL/SMBCLK) high by R12, U1.7 (SDA/SMBDAT) high by R13: it does nothing until U10 has written its configuration
                            part U1
                            related: part R11, part R12, part R13, part U10, pin U1.5, pin U1.6, pin U1.7
                            U1.5 (SMBUSz/SS_SUSPEND) selects configuration by a controller = low (datasheet SLLSEE4E section 7.5 p. 10, SMBus mode section 6 p. 7 and section 8.4.3 p. 15)
                            U1.6 (SCL/SMBCLK) selects configuration by a controller = high (datasheet SLLSEE4E section 7.5 p. 10, the interface is on with both lines high at reset section 8.4.1 p. 15)
                            U1.7 (SDA/SMBDAT) selects configuration by a controller = high (datasheet SLLSEE4E section 7.5 p. 10, the interface is on with both lines high at reset section 8.4.1 p. 15)
                            fix: strap the part for its built-in defaults or a configuration memory if it has to work before or without that controller; else note the dependency on the schematic
                            input in1:e908db9c968b565b
  warning    BOOT-8 #3an    U2 is strapped to wait for a controller, with U2.5 (SMBUSz/SS_SUSPEND) low, U2.6 (SCL/SMBCLK) high by R22, U2.7 (SDA/SMBDAT) high by R23: it does nothing until a controller has written its configuration, and none was found on its bus
                            part U2
                            related: part R22, part R23, pin U2.5, pin U2.6, pin U2.7
                            U2.5 (SMBUSz/SS_SUSPEND) selects configuration by a controller = low (datasheet SLLSEE4E section 7.5 p. 10, SMBus mode section 6 p. 7 and section 8.4.3 p. 15)
                            U2.6 (SCL/SMBCLK) selects configuration by a controller = high (datasheet SLLSEE4E section 7.5 p. 10, the interface is on with both lines high at reset section 8.4.1 p. 15)
                            U2.7 (SDA/SMBDAT) selects configuration by a controller = high (datasheet SLLSEE4E section 7.5 p. 10, the interface is on with both lines high at reset section 8.4.1 p. 15)
                            fix: strap the part for its built-in defaults or a configuration memory if it has to work before or without that controller; else note the dependency on the schematic
                            input in1:fa8c2d66342755f6
```

BOOT-8 also fires on the test schematics of other checks: `usb-14_hub_straps`.

<!-- berc:generated-end -->

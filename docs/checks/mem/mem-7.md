# `MEM-7` SD host IO voltage vs card mode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, project file: nets.speed.

<!-- berc:facts-end -->

**Looks at.** The `speed` that the [project file](../../project-file.md#give-a-net-its-current-kind-and-speed) states for the clock and data nets of an SD socket, and the supply of the host pins on them.

**What it catches.** An SD socket with a line stated faster than 3.3 V signalling goes, wired straight to an MCU, SoC or FPGA whose pins have a fixed supply above 1.8 V. High Speed mode ends at 50 MHz, or 50 Mbit/s on each data line, so a faster line means a UHS-I mode (SDR50, DDR50, SDR104). A host behind a voltage switch transceiver is not reported, nor one whose supply has a range that reaches 1.8 V in the project file or a regulator with a switched feedback.

**Why it matters.** Cards start at 3.3 V signalling; UHS-I modes run at 1.8 V, entered through a voltage switch command after which the host must change its IO voltage. A host whose SD pins cannot go to 1.8 V stays at High Speed (25 MB/s) no matter which card is inserted: not a failure, but a board that misses its throughput target, usually found after layout.

**Example.** An STM32H7R/S design that needs 50 MB/s logging: on that line the SDMMC IOs run from VDD (no separate VDDMMC), so AN5200 §1.2 recommends a voltage switch transceiver for UHS-I. Without one, the card stays at High Speed.

**How to check.** State the wanted speed on the clock net, or on a data net for DDR50, whose clock is no faster than that of High Speed:

```toml
[nets."/SD_CK"]
speed = "100 MHz"
```

Then compare with the supply of the host's SD bank: a fixed 3.3 V rail keeps the card at High Speed. Without a stated speed the check does not run. The 1.95 V of `low_signal_max` is a chosen value: 1.8 V with some 8 % of tolerance.

**Fix.** A voltage switch transceiver between host and card, a host bank on a regulator that the controller switches to 1.8 V, or accept High Speed and write that down.

**References.** AN5200 §1.1 (voltage switch transceiver), §1.2 (H7R/S: transceiver recommended for UHS-I); SD Physical Layer Simplified Specification 9.10, "Bus Speed Mode" (High Speed: 3.3 V signalling up to 50 MHz; UHS-I: 1.8 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."MEM-7"]`, or for one run with `--set MEM-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `MEM-7.high_speed_max` | 50000000 Hz | the highest clock, and bit rate of a data line, with 3.3 V signalling (High Speed mode) |
| `MEM-7.low_signal_max` | 1.95 V | the highest supply of the host's pins that gives 1.8 V signalling |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MEM-7` reports on it.

### `mem-7_uhs_on_fixed_supply`

<div class="berc-sheet" markdown>
![The test schematic mem-7_uhs_on_fixed_supply](../../assets/schematics/mem-7_uhs_on_fixed_supply.svg#only-light){ width="2293" }
![The test schematic mem-7_uhs_on_fixed_supply](../../assets/schematics/mem-7_uhs_on_fixed_supply-dark.svg#only-dark){ width="2293" }
</div>

```text
  warning    MEM-7 #ya4     /SD1_CK is to run at 100 MHz, which an SD card does only with 1.8 V signalling, and U1 drives it from +3V3, fixed at 3.3 V: the card stays at 50 MHz
                            net /SD1_CK, part J1, part U1
                            related: net +3V3, pin U1.8
                            /SD1_CK speed = 100 MHz (project mem-7_uhs_on_fixed_supply.berc.toml nets."/SD1_CK".speed)
                            U1.8 supply = +3V3 (derived the part's only supply)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a voltage switch transceiver between host and card, or a supply of the host's SD pins that switches to 1.8 V
                            input in1:3b20c80305801c38
  warning    MEM-7 #ef9     /SD4_D0 is to run at 100 MHz, which an SD card does only with 1.8 V signalling, and U4 drives it from +3V3, fixed at 3.3 V: the card stays at 50 MHz
                            net /SD4_D0, part J4, part U4
                            related: net +3V3, pin U4.3
                            /SD4_D0 speed = 100 MHz (project mem-7_uhs_on_fixed_supply.berc.toml nets."/SD4_D0".speed)
                            U4.3 supply = +3V3 (derived the part's only supply)
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: a voltage switch transceiver between host and card, or a supply of the host's SD pins that switches to 1.8 V
                            input in1:3b20c80305801c38
```

<!-- berc:generated-end -->

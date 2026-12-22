# `HS-5` Series resistors on USB D+/D-

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-10 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The USB 2.0 data lines between a transceiver and a USB connector or another transceiver, the resistors in them, and the series resistor that the transceiver's part data asks for.

**What it catches.** Resistors in series with USB D+ and D- on a PHY that does not ask for them, and a PHY that asks for them and has none or another value.

**Why it matters.** A USB 2.0 PHY's drivers are designed to match the 90 Ω differential line by themselves (SLLA414 §2.1). Extra series resistance adds to the driver impedance, lowers the high-speed swing and moves the eye away from the mask; at full speed it is mostly harmless, at 480 Mbit/s it is a compliance failure. The resistors usually come from an older reference design or from a PHY that needs them: the RP2040 and RP2350 do, 27 Ω close to the chip (RP2350 HW §5.1) between the RP2350 and its connector. The ATmega32U4 asks for 22 Ω. STM32 FS PHYs need none: AN4879 Figures 7-10 wire DP and DM straight to the connector, and its FAQ says that the matching impedance is embedded.

**Example.** An STM32H7 board with an external ULPI PHY at high speed, its D+/D- carrying 22 Ω resistors copied from an RP2040 design: enumeration works, high-speed eye tests and long cables fail.

**How to check.** better_erc (`erc_checks/src/hs/hs_5.rs`) follows D+ and D- from each transceiver through resistors, chokes and switches (at most `max_hops` parts) and adds up the resistors on the way. The [part data](../../part-database.md) gives the series resistor that the transceiver asks for (`usb_series_resistor`):

- 0: more than `negligible` ohms in a line is a finding.
- A value: a line outside `tolerance` of it is a finding, and so is a line without the resistor.

Between two transceivers the resistors may be there for either of them, so both need part data. Not judged: a transceiver without part data, and a line with a resistor whose value does not read.

**Fix.** Replace with 0 Ω or remove; keep the resistor only where the PHY's datasheet asks for it, at the value it gives.

**References.** RP2350 HW §5.1 (USB, 27 Ω series termination); AN4879 §3.1 (Figures 7-10); SLLA414 §2.1; USB 2.0.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."HS-5"]`, or for one run with `--set HS-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `HS-5.max_hops` | 4 parts | how many parts in series (resistors, chokes, switches, capacitors) a line may pass between its two ends |
| `HS-5.negligible` | 5 ohm | the series resistance of a line that still counts as none |
| `HS-5.tolerance` | 0.3 | how far the series resistance may be from the value the datasheet asks for, as a fraction of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only HS-5` reports on it.

### `hs-5_usb_series_resistors`

<div class="berc-sheet" markdown>
![The test schematic hs-5_usb_series_resistors](../../assets/schematics/hs-5_usb_series_resistors.svg#only-light){ width="2751" }
![The test schematic hs-5_usb_series_resistors](../../assets/schematics/hs-5_usb_series_resistors-dark.svg#only-dark){ width="2751" }
</div>

```text
  warning    HS-5 #8cc      U1 needs no series resistors on USB D+ and D-, but R1 and R2 put 22 Ω in the lines to J1
                            net /U1_DM, net /U1_DP, part R1, part R2, part U1
                            related: part J1
                            U1 series resistor = none needed (datasheet AN4879 section 4 p. 19, matching impedance embedded)
                            fix: 0 Ω in their place, or none: they add to the driver's own matched impedance
                            input in1:5ad2d01b36df7987
  warning    HS-5 #f3k      U3 asks for 22 Ω in series with USB D+ and D-, but the lines to J3 have none
                            net /U3_DM, net /U3_DP, part U3
                            related: part J3
                            U3 series resistor = 22 Ω (datasheet Atmel-7766J section 21.5 p. 259)
                            fix: the resistor the datasheet gives in each line, close to the transceiver
                            input in1:2fa6abf08b4e0199
  warning    HS-5 #wvq      U4 asks for 22 Ω in series with USB D+ and D-, but the lines to J4 have 100 Ω (R5 and R6)
                            net /U4_DM, net /U4_DP, part R5, part R6, part U4
                            related: part J4
                            U4 series resistor = 22 Ω (datasheet Atmel-7766J section 21.5 p. 259)
                            fix: the resistor the datasheet gives in each line, close to the transceiver
                            input in1:c4e32a82f74c5a40
```

<!-- berc:generated-end -->

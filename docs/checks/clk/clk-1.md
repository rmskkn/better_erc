# `CLK-1` MCU with CAN or USB and no crystal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-12 |

**Data it needs:** graph, part classes, rails, pin roles, pin functions, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The USB and CAN pins of an MCU that are in use, what is on its clock inputs, and the error of its internal clock from the part database.

**What it catches.** A controller that uses USB or CAN while it has no crystal, crystal oscillator or other accurate clock, and no internal clock that is good enough for that interface.

**Why it matters.** Full-speed USB needs ±0.25 % and high speed ±500 ppm (USB 2.0 §7.1.11); CAN needs a few tenths of a percent at higher bit rates. Internal RC oscillators are trimmed to about 1 % at 25 °C and drift with temperature (RM0008 §7.2.2, AN5096 §2.2): enumeration works on the bench and fails in the cold. Some parts have a USB-grade internal clock: the STM32G0B1's HSI48 trimmed by the clock recovery system from the USB SOF packets (AN5096 §2.3). That exception covers USB device mode only, never CAN.

**Example.** An STM32F103 USB device without a crystal: the USB clock comes from the PLL (RM0008 §7.2.3), and with the PLL on the 1 % HSI the board enumerates on some hosts and not others.

**How to check.** better_erc (`erc_checks/src/clk/clk_1.rs`) takes the MCUs whose USB data pins reach a connector or a USB IC, or whose CAN pins reach a transceiver (`NET-12`). The part database (`CFG-5`) says how far the best internal clock may be off for each interface, `clock_error_usb` and `clock_error_can`. An error above `usb_tolerance` or `can_tolerance` needs a clock source: a fitted crystal or oscillator, a connector, another MCU or a clock output on one of the part's clock inputs, directly or through a series resistor or capacitor. Without one, the MCU is a finding.

An MCU without these figures is not judged, since it may trim its internal clock by the USB frames. A 32 kHz crystal counts as a clock source, because some parts trim an internal clock by it. USB through an external ULPI PHY is not judged: the PHY brings the clock.

The default of `usb_tolerance` is the full-speed limit of USB 2.0. That of `can_tolerance`, 0.5 %, is a chosen value: what CAN tolerates follows from the bit rate and the bit timing.

**Fix.** A crystal or oscillator; for USB device only on parts with CRS-style trimming, document the choice.

**References.** USB 2.0 §7.1.11; RM0008 §7.2.2-7.2.3; AN5096 §2.2-2.3; RP2350 HW §4 (USB needs the external crystal).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-1"]`, or for one run with `--set CLK-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-1.usb_tolerance` | 0.0025 | largest clock error of full-speed USB, as a fraction (USB 2.0 section 7.1.11) |
| `CLK-1.can_tolerance` | 0.005 | largest clock error accepted for CAN, as a fraction; a slow bus tolerates more |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-1` reports on it.

### `clk-1_usb_can_without_crystal`

<div class="berc-sheet" markdown>
![The test schematic clk-1_usb_can_without_crystal](../../assets/schematics/clk-1_usb_can_without_crystal.svg#only-light){ width="2092" }
![The test schematic clk-1_usb_can_without_crystal](../../assets/schematics/clk-1_usb_can_without_crystal-dark.svg#only-dark){ width="2092" }
</div>

```text
  error      CLK-1 #4js     U1 has no crystal or clock source: USB at U1.33 PA12 needs 0.25 % and the internal clock is off by up to 2.5 %
                            part U1
                            related: pin U1.33
                            internal clock error for USB = 2.5 % (datasheet DocID13587 table 24 p. 56, factory-calibrated HSI, -40 to 105 °C)
                            fix: a crystal or an oscillator on the MCU's clock input
                            input in1:54ebb4fe182dc084
  error      CLK-1 #wkj     U3 has no crystal or clock source: CAN at U3.46 PB9 needs 0.5 % and the internal clock is off by up to 2.5 %
                            part U3
                            related: pin U3.46
                            internal clock error for CAN = 2.5 % (datasheet DocID13587 table 24 p. 56, factory-calibrated HSI, -40 to 105 °C)
                            fix: a crystal or an oscillator on the MCU's clock input
                            input in1:720c3edae01e5b0f
```

<!-- berc:generated-end -->

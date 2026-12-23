# `LEAK-3` NC pins: set them to analog or pull them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** parts without `reset_input` data.

**Data it needs:** graph, part data.

<!-- berc:facts-end -->

**Looks at.** The pins that the [part database](../../part-database.md) marks as inputs from reset on (`reset_input`), and which of them are unconnected.

**What it catches.** Unconnected pins of a fitted part, such as an MCU or an IO expander, that come out of reset as inputs with nothing to hold them. They are listed with what the firmware has to do. Pins that reset to analog mode or have a pull in reset are not reported.

**Why it matters.** A floating digital input sits somewhere between the thresholds, both input transistors conduct a little, and the pin draws current and may toggle with noise. Some MCUs reset their pins to analog mode (input buffer off, no leak), others to floating input, where every unused pin leaks until firmware changes it. Which one decides whether the board needs firmware care or nothing.

**Example.** An STM32F103 whose pins come out of reset as floating inputs: twenty unused pins left so in a low-power product add measurable current in Stop mode. An STM32G0 resets its pins to analog, so its spares cost nothing until firmware touches them.

**How to check.** For each fitted part, take the pins that its datasheet says are inputs without a pull after reset, and report those with a no-connect flag or with nothing else on their net, one finding for each part. A part without this data is not judged. Whether the firmware sets the pins up later cannot be seen in the schematic.

**Fix.** Configure unused pins as analog (or output low) in firmware; for parts without an analog mode, enable an internal pull or tie them through a resistor.

**References.** AN4899 §6.1 "Avoid floating unused pin", §7.1 "Configure unused GPIO input as analog input"; RM0008 §9.1.1 (STM32F1 pins in Input Floating mode during and after reset); SCBA004 §1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LEAK-3` reports on it.

### `leak-3_spare_pins`

<div class="berc-sheet" markdown>
![The test schematic leak-3_spare_pins](../../assets/schematics/leak-3_spare_pins.svg#only-light){ width="1505" }
![The test schematic leak-3_spare_pins](../../assets/schematics/leak-3_spare_pins-dark.svg#only-dark){ width="1505" }
</div>

```text
  suggestion LEAK-3 #b8s    U1: 3 unconnected pins are floating inputs from reset on, and may draw current and toggle with noise until firmware sets them up: PA0, PC0 and PC1
                            part U1
                            related: pin U1.8, pin U1.9, pin U1.14
                            U1 pins after reset = input without a pull (RM0008 section 9.1.1 p. 160) (partdb builtin:st/stm32f101-f102-f105-f107.toml STM32F101/F102/F105/F107)
                            fix: have the firmware set unused pins to analog mode, or to an output driven low, early after reset; where it cannot, hold them with a pull
                            input in1:8765d83c8d98ec96
```

LEAK-3 also fires on the test schematics of other checks: `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-4_crystal_pin_loads`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`.

<!-- berc:generated-end -->

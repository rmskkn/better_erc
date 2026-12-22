# `MUX-5` Debug pins reused as GPIO

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-12 |

**Data it needs:** graph, part classes, rails, pin roles, signal following. **Folds in:** [`DBG-1`](../dbg/dbg-1.md).

<!-- berc:facts-end -->

**Looks at.** The SWDIO and SWCLK pins of each MCU, SoC and FPGA, or TCK, TMS, TDI and TDO on a part without SWD: from the vendor's pin data, the pin's name and its alternates. What is on their nets, directly or behind one resistor, and whether a connector or test point reaches the part's reset.

**What it catches.** SWDIO, SWCLK, TCK, TMS, TDI, TDO (or a SoC's JTAG) used for an application signal, so the firmware must reconfigure them as GPIO.

**Why it matters.** Once the firmware takes the pins, the debugger cannot attach; flashing then needs connect-under- reset (if `NRST` is wired to the probe) or the ROM bootloader. A load on the pin also fights the debug pulls: SWDIO comes up with a pull-up, SWCLK with a pull-down (AN5096 §4.3.2), and driving them the other way wastes current (AN4899 §6.6).

**Example.** An STM32 board that uses PA13/PA14 for two LEDs because "all other pins were taken": the second firmware image locks the debugger out, and production programming has to change to connect-under-reset.

**How to check.** Report a debug pin that the firmware can take as GPIO and that drives an LED, a transistor's gate or base, or a control pin (enable, reset, chip select, interrupt and the like), an I2C pin or a UART pin of another IC, or whose alternate chosen in the schematic belongs to another peripheral. Connectors, test points, pulls, analog switches, level translators and other processors on the net are part of a debug path and no finding, and neither is a load of a kind not listed here. The JTAG-only pins of a part with SWD are free to use. The finding is a warning instead of an error when a probe reaches the reset pin: connect-under-reset still works.

**Fix.** Keep debug pins for debug; if one must be shared, make it an input with a weak load and wire NRST to the debug connector.

**References.** AN5096 §4.3.2; AN4899 §6.6.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-5` reports on it.

### `mux-5_debug_pins_reused`

<div class="berc-sheet" markdown>
![The test schematic mux-5_debug_pins_reused](../../assets/schematics/mux-5_debug_pins_reused.svg#only-light){ width="2569" }
![The test schematic mux-5_debug_pins_reused](../../assets/schematics/mux-5_debug_pins_reused-dark.svg#only-dark){ width="2569" }
</div>

```text
  error      MUX-5 #42f     debug pin U1.36 PA14 goes to Q1.1 G: once the firmware takes the pin, no probe can attach, and none reaches its reset
                            net /CTRL, pin U1.36
                            related: pin Q1.1
                            U1.36 use = goes to Q1.1 G (derived pin name `G` on a MOSFET)
                            fix: move the signal to another pin; if the pin must be shared, a weak load on it, and the reset pin on the debug connector
  error      MUX-5 #jb5     debug pin U1.35 PA13 drives LED D1: once the firmware takes the pin, no probe can attach, and none reaches its reset
                            net /STATUS, pin U1.35
                            related: part D1
                            U1.35 use = drives LED D1 (derived class from the library symbol)
                            fix: move the signal to another pin; if the pin must be shared, a weak load on it, and the reset pin on the debug connector
  warning    MUX-5 #v20     debug pin U2.35 PA13 goes to U5.3 SCL: once the firmware takes the pin, a probe can attach under reset only
                            net /I2C_SCL, pin U2.35
                            related: pin U5.3
                            U2.35 use = goes to U5.3 SCL (derived pin name `SCL` on a IC)
                            fix: move the signal to another pin; if the pin must be shared, a weak load on it, and the reset pin on the debug connector
  warning    MUX-5 #rpz     debug pin U2.36 PA14 goes to U5.4 SDA: once the firmware takes the pin, a probe can attach under reset only
                            net /I2C_SDA, pin U2.36
                            related: pin U5.4
                            U2.36 use = goes to U5.4 SDA (derived pin name `SDA` on a IC)
                            fix: move the signal to another pin; if the pin must be shared, a weak load on it, and the reset pin on the debug connector
```

MUX-5 also fires on the test schematics of other checks: `dbg-1_swd_not_connected`.

<!-- berc:generated-end -->

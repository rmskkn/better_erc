# `CLK-10` Crystal frequency outside the range the part's oscillator supports

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The frequency of a crystal (its value, or the one frequency its description names) and the crystal frequencies that the part on its nets takes, `frequency_in` in the part database.

**What it catches.** A crystal frequency outside the range that the oscillator it is connected to is specified for.

**Why it matters.** Oscillator amplifiers are designed for a range: the STM32G0B1 HSE takes 4-48 MHz (STM32G0B1 Table 42); the RP2350 XOSC 1-50 MHz but its PLL needs at least 5 MHz (RP2350 §8.2.1); some boot ROMs assume one frequency (the ESP32 firmware supports only a 40 MHz crystal, ESP32 checklist). Outside, the oscillator does not start, or the ROM's UART and USB run at the wrong rate.

**Example.** A 3.6864 MHz UART-friendly crystal on an STM32G0's HSE: below the 4 MHz minimum, it may or may not start.

**How to check.** The crystal frequency against `frequency_in` of each part with an oscillator pin on the crystal's nets. The range is the main oscillator's, so the pins of a separate 32 kHz oscillator (`OSC32_IN`) are left out, and so is a part without the figure. A narrower range that a PLL or a boot ROM needs is not checked.

**Fix.** A crystal inside the range; for odd frequencies, derive them with the PLL.

**References.** STM32G0B1 Table 42; RP2350 §8.2.1; ESP32 checklist (Clock Source); AN2867 §3.4 (note on the range).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-10` reports on it.

### `clk-10_crystal_frequency`

<div class="berc-sheet" markdown>
![The test schematic clk-10_crystal_frequency](../../assets/schematics/clk-10_crystal_frequency.svg#only-light){ width="2859" }
![The test schematic clk-10_crystal_frequency](../../assets/schematics/clk-10_crystal_frequency-dark.svg#only-dark){ width="2859" }
</div>

```text
  error      CLK-10 #888    crystal Y1 is 54 MHz, but the oscillator of U1 at U1.3 (XIN) and U1.4 (XOUT) takes at most 15 MHz: it may never start
                            part U1, part Y1
                            related: pin U1.3, pin U1.4
                            Y1 frequency = 54 MHz (sch clk-10_crystal_frequency.kicad_sch)
                            U1 crystal frequency = at most 15 MHz (RP-008371-DS-3 section 2.16.1 p. 211) (partdb builtin:raspberrypi/rp2040.toml RP2040)
                            fix: a crystal inside the range; make an odd frequency with the PLL
                            input in1:2089b580fbe3994f
  error      CLK-10 #61w    crystal Y3 is 32.768 kHz, but the oscillator of U3 at U3.3 (XIN) and U3.4 (XOUT) takes at least 1 MHz: it may never start
                            part U3, part Y3
                            related: pin U3.3, pin U3.4
                            Y3 frequency = 32.768 kHz (sch clk-10_crystal_frequency.kicad_sch)
                            U3 crystal frequency = at least 1 MHz (RP-008371-DS-3 section 2.16.1 p. 211) (partdb builtin:raspberrypi/rp2040.toml RP2040)
                            fix: a crystal inside the range; make an odd frequency with the PLL
                            input in1:f52b8acbfb0f4d41
```

<!-- berc:generated-end -->

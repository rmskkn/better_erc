# `CLK-9` Crystal ESR and drive level vs the oscillator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** the drive level itself (needs a measured swing); STM32 parts without gm data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Crystals on the main oscillator of a part: their frequency, CL, ESR and C0, the resistor in series with them, and the part data of the oscillator, `osc_gm_crit` or `osc_gm`, and `osc_series_resistor`.

**What it catches.** A crystal whose critical gain gmcrit = 4 · (ESR + Rext) · (2πF)² · (C0 + CL)² is above the highest one that the oscillator starts (Gm_crit_max), or leaves a gain margin gm / gmcrit under 5 where the datasheet states the transconductance gm instead. Also a crystal wired straight to an oscillator output whose maker asks for a series resistor.

**Why it matters.** Below a gain margin of 5 the oscillator may start in the lab and not in production or at temperature (AN2867 §3.4). Above its rated drive level the crystal ages fast or cracks; the fix is a series resistor at the oscillator output (AN2867 §3.5). That resistor lowers the gain margin in turn, so the critical gain is computed with it.

**Example.** An STM32G0 starts crystals up to 1.5 mA/V. A 25 MHz crystal with 40 Ω ESR, 5 pF shunt and 18 pF load capacitance needs 2.1 mA/V; the same crystal for 8 pF needs 0.7 mA/V. Raspberry Pi pairs the RP2350's oscillator with a 50 Ω crystal and a 1 kΩ series resistor so a 3.3 V IOVDD does not overdrive it; at a lower IOVDD the same resistor leaves too little amplitude (RP2350 HW §4).

**How to check.** Compute gmcrit from the crystal's fields (`CL`, `ESR`) or part data and compare it with the oscillator's figure. A crystal that states no CL or ESR and an oscillator without data are not judged, and a missing C0 counts as zero, so the result is then a lower bound. Crystals of 32.768 kHz are `CLK-11`. The drive level itself is not computed: it follows from the voltage swing at the crystal, which AN2867 §3.5.2 has measured on the board.

**Fix.** A crystal with lower ESR or CL, the resistor value from AN2867 §3.5.3, or the vendor's recommended crystal.

**References.** AN2867 §3.4-3.5; RP2350 HW §4-4.1.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-9"]`, or for one run with `--set CLK-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-9.gain_margin_min` | 5 | lowest ratio of the oscillator's transconductance to the critical gain of its crystal, for an oscillator whose datasheet states no highest critical gain (ST AN2867 section 3.4) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-9` reports on it.

### `clk-9_heavy_crystal`

<div class="berc-sheet" markdown>
![The test schematic clk-9_heavy_crystal](../../assets/schematics/clk-9_heavy_crystal.svg#only-light){ width="2523" }
![The test schematic clk-9_heavy_crystal](../../assets/schematics/clk-9_heavy_crystal-dark.svg#only-dark){ width="2523" }
</div>

```text
  warning    CLK-9 #e9a     crystal Y1 needs a gain of 2.09 mA/V from the oscillator of U1 at U1.8 (PF0-OSC_IN) and U1.9 (PF1-OSC_OUT), which is sure to start only 1.5 mA/V: it may start on the bench and not in production or in the cold
                            part U1, part Y1
                            related: pin U1.8, pin U1.9
                            U1 highest critical gain = 1.5 mA/V (partdb builtin:st/stm32g0b1.toml STM32G0B1)
                            Y1 frequency = 25 MHz (sch clk-9_heavy_crystal.kicad_sch)
                            Y1 CL = 18 pF (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y1 ESR = 40 Ω (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y1 C0 = 5 pF (partdb builtin:ecs/ecx-32.toml ECX-32)
                            fix: a crystal with a lower load capacitance or series resistance
                            input in1:2ae8564998f5c1b3
  warning    CLK-9 #wfv     crystal Y3 with R3 of 1 kΩ in series needs a gain of 15.99 mA/V from the oscillator of U3 at U3.8 (PF0-OSC_IN), which is sure to start only 1.5 mA/V: it may start on the bench and not in production or in the cold
                            part U3, part Y3
                            related: part R3, pin U3.8
                            U3 highest critical gain = 1.5 mA/V (partdb builtin:st/stm32g0b1.toml STM32G0B1)
                            Y3 frequency = 24 MHz (sch clk-9_heavy_crystal.kicad_sch)
                            Y3 CL = 8 pF (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y3 ESR = 40 Ω (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y3 C0 = 5 pF (partdb builtin:ecs/ecx-32.toml ECX-32)
                            fix: a smaller series resistor, or a crystal with a lower load capacitance or series resistance
                            input in1:4959cc7b981c2de8
  warning    CLK-9 #rzy     crystal Y5 is wired straight to the oscillator output of U5 at U5.22 (XOUT), whose maker asks for about 1 kΩ in series: the crystal may be driven above its rated level, age fast and fail
                            part U5, part Y5
                            related: pin U5.22
                            U5 series resistor = 1 kΩ (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: 1 kΩ between the output and the crystal with its load capacitor, less at a lower supply voltage
                            input in1:bbb804fa6d51c843
```

<!-- berc:generated-end -->

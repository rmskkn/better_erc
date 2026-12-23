# `LVL-15` Single-MOSFET open-drain shifter on a fast push-pull line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-10, NET-12 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** N-channel MOSFETs with the gate at a rail and a pulled-up signal on the drain, the interface of that signal, and the pull-ups and capacitors on the side that listens.

**What it catches.** A BSS138 shifter on SPI, WS2812 data, a fast clock or another push-pull line that needs sharp edges.

**Why it matters.** Rising edges on the side behind the FET come only from that side's pull-up into the line capacitance: 10 kΩ and 20 pF is a 200 ns time constant, so a 4 MHz SPI clock never reaches the high level. Falling edges are fine, which makes the failure look like a duty-cycle or timing problem.

**Example.** A 3.3 V MCU driving a 5 V WS2812 chain through a BSS138 with 10 kΩ pull-ups: the 800 kHz bit timing needs a 0.4 µs high pulse, and the edge alone eats most of it; the first LED reads garbage.

**How to check.** Recognise the shifter: gate on a rail, or pulled only to one, and a pull-up on the drain to a rail at least as high. Then classify the signal (`NET-12`, following the line with `NET-10`): a clock or data pin of an SPI slave, a clock pin, the data input of an LED with a controller, or a net named after SPI, a debug port or LED data. On such a line, estimate the rise time from 10 % to 90 % as 2.2 · R · C, with the pull-ups of the side that listens and `line_capacitance` (20 pF) plus the capacitors on the line. More than `rise_time_max` (100 ns) is a finding. Without a known direction both sides must be that slow. I2C and other open-drain lines are left out. Pass-gate translators without acceleration (PCA9306 class) have the same limit but are not judged. The 100 ns and 20 pF are chosen values. Both transistors of a dual part are judged.

**Fix.** A buffer with the higher supply and TTL thresholds (74AHCT1G125) or a direction-controlled translator.

**References.** AN10441 §2 (intended for I2C); SCEA035A §3-4; Wikipedia, Level shifter.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LVL-15"]`, or for one run with `--set LVL-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LVL-15.rise_time_max` | 0.0000001 s | the longest rise time of a fast line, from 10 % to 90 % |
| `LVL-15.line_capacitance` | 0.00000000002 F | the capacitance of the line, its pins and the MOSFET, beside the capacitors on it |
| `LVL-15.series_max` | 1000 ohm | the largest series resistor a signal is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LVL-15` reports on it.

### `lvl-15_mosfet_on_fast_lines`

<div class="berc-sheet" markdown>
![The test schematic lvl-15_mosfet_on_fast_lines](../../assets/schematics/lvl-15_mosfet_on_fast_lines.svg#only-light){ width="2330" }
![The test schematic lvl-15_mosfet_on_fast_lines](../../assets/schematics/lvl-15_mosfet_on_fast_lines-dark.svg#only-dark){ width="2330" }
</div>

```text
  warning    LVL-15 #zq3    MOSFET Q8 shifts the level of a fast line (SPI), and only R16 (10 kΩ) raises /DUAL_CLK_5V: about 439 ns from 10 % to 90 %, more than 100 ns (estimate)
                            net /DUAL_CLK_5V, part Q8
                            related: part R16, pin Q8.6, pin U7.6
                            signal = SPI (derived pin U7.6 (CLK) on the line)
                            line capacitance = 20 pF (assumed LVL-15.line_capacitance and the capacitors on the line)
                            fix: a buffer on the higher supply with TTL inputs, or a translator with a direction pin or fixed directions
                            input in1:3a4d98fda67eb2b6
  warning    LVL-15 #fm4    MOSFET Q8 shifts the level of a fast line (SPI), and only R18 (10 kΩ) raises /DUAL_MOSI_5V: about 439 ns from 10 % to 90 %, more than 100 ns (estimate)
                            net /DUAL_MOSI_5V, part Q8
                            related: part R18, pin Q8.3, pin U7.5
                            signal = SPI (derived pin U7.5 (DI) on the line)
                            line capacitance = 20 pF (assumed LVL-15.line_capacitance and the capacitors on the line)
                            fix: a buffer on the higher supply with TTL inputs, or a translator with a direction pin or fixed directions
                            input in1:3a4d98fda67eb2b6
  warning    LVL-15 #byt    MOSFET Q1 shifts the level of a fast line (SPI), and only R2 (10 kΩ) raises /FLASH_CLK: about 439 ns from 10 % to 90 %, more than 100 ns (estimate)
                            net /FLASH_CLK, part Q1
                            related: part R2, pin Q1.3, pin U2.6
                            signal = SPI (derived pin U2.6 (CLK) on the line)
                            line capacitance = 20 pF (assumed LVL-15.line_capacitance and the capacitors on the line)
                            fix: a buffer on the higher supply with TTL inputs, or a translator with a direction pin or fixed directions
                            input in1:3a4d98fda67eb2b6
  warning    LVL-15 #zmb    MOSFET Q2 shifts the level of a fast line (LED data), and only R4 (10 kΩ) raises /LED_DATA: about 439 ns from 10 % to 90 %, more than 100 ns (estimate)
                            net /LED_DATA, part Q2
                            related: part R4, pin D9.4, pin Q2.3
                            signal = LED data (derived pin D9.4 (DIN) on the line)
                            line capacitance = 20 pF (assumed LVL-15.line_capacitance and the capacitors on the line)
                            fix: a buffer on the higher supply with TTL inputs, or a translator with a direction pin or fixed directions
                            input in1:3a4d98fda67eb2b6
```

<!-- berc:generated-end -->

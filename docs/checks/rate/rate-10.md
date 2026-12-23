# `RATE-10` LED current above its maximum forward current

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5 |

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data. **Folds in:** [`RATE-7`](rate-7.md).

<!-- berc:facts-end -->

**Looks at.** The voltages of the rails at both ends of an LED's path, the resistors in the path, and the LED's forward voltage and maximum forward current from the part database.

**What it catches.** An LED whose current, set by its series resistor (or a driver), exceeds its maximum DC forward current.

**Why it matters.** Overdriven LEDs dim quickly and fail. Indicator LEDs in small packages are rated only 20-30 mA, and a resistor sized for 3.3 V moved onto a 5 V or 12 V rail multiplies the current.

**Example.** A green APT1608SGC (DC forward current 25 mA maximum, forward voltage about 2.2 V) on 5 V with a 68 Ω resistor: (5 − 2.2) / 68 ≈ 41 mA, well above the rating.

**How to check.** The current is the voltage between the two rails, less the forward voltages of the LEDs in the path, over the series resistance. It uses the highest voltage of the upper rail, the typical forward voltage and every transistor in the path switched on, and must not exceed the maximum continuous forward current. Such an LED is usually too bright as well, so the finding takes in the one of [RATE-7](rate-7.md) on the same LED.

The check says nothing about an LED at an IC pin, because the pin limits the current too, about LEDs that share one resistor in parallel, about an LED without any resistor ([DRV-17](../drv/drv-17.md)), or about an LED without both figures in the part database. A transistor with a resistor to ground may be a current source, so its path is left out. The maximum is the one at 25 °C, so a hot board needs more margin.

**Fix.** A larger series resistor; a constant-current driver for power LEDs.

**References.** Kingbright APT1608SGC datasheet, absolute maximum ratings ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)); Wikipedia, Light-emitting diode "Power sources".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-10` reports on it.

### `rate-10_led_current`

<div class="berc-sheet" markdown>
![The test schematic rate-10_led_current](../../assets/schematics/rate-10_led_current.svg#only-light){ width="2595" }
![The test schematic rate-10_led_current](../../assets/schematics/rate-10_led_current-dark.svg#only-dark){ width="2595" }
</div>

```text
  warning    RATE-10 #aeq   D1 (150060RS75000) carries about 44.1 mA from +5V through R1, above its maximum forward current of 30 mA (also RATE-7)
                            part D1
                            related: net +5V, part R1
                            +5V voltage = 5 V (derived voltage from the net name)
                            D1 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            maximum forward current = 30 mA (150060RS75000 absolute maximum ratings p. 1, continuous) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            fix: a larger series resistor, or a constant-current driver for a power LED
                            input in1:25fa302f5bf935f0
  warning    RATE-10 #t36   D3 (150060VS75000) carries about 66.7 mA from +12V through R3, above its maximum forward current of 30 mA (also RATE-7)
                            part D3
                            related: net +12V, part R3
                            +12V voltage = 12 V (derived voltage from the net name)
                            D3 forward voltage = 2 V (150060VS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060VS75000)
                            maximum forward current = 30 mA (150060VS75000 absolute maximum ratings p. 1, continuous) (partdb builtin:wurth/wl-smcw-red-green.toml 150060VS75000)
                            fix: a larger series resistor, or a constant-current driver for a power LED
                            input in1:e9971ecbab7f62ef
  warning    RATE-10 #cne   D5 (150060RS75000) carries about 53.3 mA from +12V through R5, above its maximum forward current of 30 mA (also RATE-7)
                            part D5
                            related: net +12V, part D6, part R5
                            +12V voltage = 12 V (derived voltage from the net name)
                            D6 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            D5 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            maximum forward current = 30 mA (150060RS75000 absolute maximum ratings p. 1, continuous) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            fix: a larger series resistor, or a constant-current driver for a power LED
                            input in1:6aaabcd73f23d29c
  warning    RATE-10 #3at   D6 (150060RS75000) carries about 53.3 mA from +12V through R5, above its maximum forward current of 30 mA (also RATE-7)
                            part D6
                            related: net +12V, part D5, part R5
                            +12V voltage = 12 V (derived voltage from the net name)
                            D5 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            D6 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            maximum forward current = 30 mA (150060RS75000 absolute maximum ratings p. 1, continuous) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            fix: a larger series resistor, or a constant-current driver for a power LED
                            input in1:0d4c2a96d1727947
```

<!-- berc:generated-end -->

# `RATE-7` LED too bright

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-5 |

**Missing:** PWM, light pipes.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The voltages at both ends of an LED's path, or the IC pin that drives it, the resistors in the path, and the LED's forward voltage and luminous intensity from the part database.

**What it catches.** An indicator LED driven at a current that makes it far brighter than an indicator needs, typically because the series resistor was chosen for an old, dim LED type.

**Why it matters.** Modern InGaN and AlGaInP LEDs give at 1-2 mA what old GaP LEDs gave at 20 mA. An indicator at 10-20 mA is glaring in a dark room, wastes current on battery products, lights up a whole enclosure through its light pipe, and heats up small packages. Bright status LEDs are also a common complaint in user reviews of finished products.

**Example.** Two LEDs in the same 1608 package from one vendor: the APT1608SGC (GaP green) gives 12 mcd typical at 20 mA; the APT1608LZGCK (InGaN green) gives 100 mcd typical at 2 mA. Swapping the second in for the first with the same 150 Ω resistor on 5 V (about 15 mA) makes an indicator several hundred millicandela bright.

**How to check.** The current is the voltage across the path, less the typical forward voltage, over the series resistance, with every transistor in the path on and a pin at its supply or at 0 V. The intensity is taken to grow with the current from the datasheet's typical value. An LED above `brightness_max` (100 mcd) is reported. That limit is a chosen value: no standard gives one for indicators. An LED that [RATE-10](rate-10.md) reports is reported there only.

The check says nothing about an LED without a luminous intensity in the part database, about LEDs that share a resistor, or about an LED without any resistor ([DRV-17](../drv/drv-17.md)). It does not know of a light pipe or of PWM, which both make an LED dimmer than its current says.

**Fix.** A larger series resistor (1-2 mA for indicators with modern LEDs), or PWM dimming from firmware.

**References.** Kingbright APT1608SGC datasheet ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608SGC.pdf)) and APT1608LZGCK datasheet ([kingbrightusa.com](https://www.kingbrightusa.com/images/catalog/SPEC/APT1608LZGCK.pdf)), luminous intensity tables; Wikipedia, Light-emitting diode "Considerations for use" ([en.wikipedia.org/wiki/Light-emitting_diode](https://en.wikipedia.org/wiki/Light-emitting_diode)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RATE-7"]`, or for one run with `--set RATE-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RATE-7.brightness_max` | 100 mcd | the luminous intensity above which an indicator LED is too bright to look at in a dim room |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-7` reports on it.

### `rate-7_led_brightness`

<div class="berc-sheet" markdown>
![The test schematic rate-7_led_brightness](../../assets/schematics/rate-7_led_brightness.svg#only-light){ width="2683" }
![The test schematic rate-7_led_brightness](../../assets/schematics/rate-7_led_brightness-dark.svg#only-dark){ width="2683" }
</div>

```text
  warning    RATE-7 #w46    D1 (150060RS75000) gives about 250 mcd at 20 mA from +5V through R1: an indicator needs a few millicandela, and one above 100 mcd glares in a dim room (estimate)
                            part D1
                            related: net +5V, part R1
                            +5V voltage = 5 V (derived voltage from the net name)
                            D1 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            D1 luminous intensity = 250 mcd at 20 mA (150060RS75000 electrical and optical properties p. 2) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            brightest indicator = 100 mcd (assumed RATE-7.brightness_max)
                            fix: a larger series resistor: 1 mA to 2 mA is enough for an indicator with a modern LED
                            input in1:cca27f880d33718b
  warning    RATE-7 #7ch    D3 (150060RS75000) gives about 162 mcd at 13 mA from U1.3 (PA0) through R3: an indicator needs a few millicandela, and one above 100 mcd glares in a dim room (estimate)
                            part D3
                            related: net +3V3, part R3, pin U1.3
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            D3 forward voltage = 2 V (150060RS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            D3 luminous intensity = 250 mcd at 20 mA (150060RS75000 electrical and optical properties p. 2) (partdb builtin:wurth/wl-smcw-red-green.toml 150060RS75000)
                            brightest indicator = 100 mcd (assumed RATE-7.brightness_max)
                            fix: a larger series resistor: 1 mA to 2 mA is enough for an indicator with a modern LED
                            input in1:93bad54198a35aee
```

RATE-7 also fires on the test schematics of other checks: `rate-10_led_current`, `rate-24_led_reverse_voltage`.

<!-- berc:generated-end -->

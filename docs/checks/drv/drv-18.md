# `DRV-18` LED forward voltage above its rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-5 |

**Data it needs:** graph, part classes, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** LEDs in series between a rail or a logic output and a ground, a rail or an IC pin, their forward voltages (the part database, else the colour in the value, description or symbol name), and the voltage across them.

**What it catches.** An LED (or several in series) whose total forward voltage is at or above the voltage driving it, so it never lights, or lights only faintly on the best part.

**Why it matters.** Forward voltage depends on the colour: red about 1.8-2.2 V, green 2-3.3 V, blue and white 2.8-3.6 V. A white LED on 1.8 V does not light at all; on 3.3 V with a GPIO and a resistor it lights dimly and varies part to part; two reds in series on 3.3 V barely glow.

**Example.** A white indicator LED on a 1.8 V IO rail of an FPGA bank: it never lights, and nobody notices until assembly.

**How to check.** The typical forward voltages of the chain, added up, against the highest voltage of the rail or of the output's supply. Without part data the lowest usual voltage of the colour is used (`red_forward` 1.8 V, `green_forward` 2.0 V, `blue_forward` 2.8 V, also for white), and the finding is an estimate. A chain fed by a boost converter's switching node, a charge pump or an LED driver's output, one that branches, and an LED of unknown colour are not reported. An IC that sinks the current of LEDs on a higher rail is judged against that rail.

These three voltages are chosen values, not datasheet figures.

**Fix.** Power the LED from a higher rail and switch it with a transistor, choose a lower-Vf colour, or use a driver with a boost.

**References.** Wikipedia, LED circuit "Power source considerations"; the LED datasheet (VF at the operating current).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRV-18"]`, or for one run with `--set DRV-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRV-18.red_forward` | 1.8 V | the lowest usual forward voltage of a red, orange, amber or yellow LED without part data |
| `DRV-18.green_forward` | 2 V | the lowest usual forward voltage of a green LED without part data |
| `DRV-18.blue_forward` | 2.8 V | the lowest usual forward voltage of a blue or white LED without part data |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRV-18` reports on it.

### `drv-18_led_forward_voltage`

<div class="berc-sheet" markdown>
![The test schematic drv-18_led_forward_voltage](../../assets/schematics/drv-18_led_forward_voltage.svg#only-light){ width="2763" }
![The test schematic drv-18_led_forward_voltage](../../assets/schematics/drv-18_led_forward_voltage-dark.svg#only-dark){ width="2763" }
</div>

```text
  error      DRV-18 #5mw    D1 needs 2.8 V forward, but +1V8 gives at most 1.8 V: it never lights, or only faintly (estimate)
                            part D1
                            related: net +1V8
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            D1 forward voltage = 2.8 V (assumed lowest usual forward voltage by colour (white), DRV-18 default)
                            fix: a higher rail with a transistor that switches the LED, a colour with a lower forward voltage, or a boosting LED driver
                            input in1:3f9c6d880be933ad
  error      DRV-18 #n84    D2 and D3 in series need 3.6 V forward, but +3V3 gives at most 3.3 V: they never light, or only faintly (estimate)
                            part D2, part D3
                            related: net +3V3
                            +3V3 voltage = 3.3 V (derived voltage from the net name)
                            D2 forward voltage = 1.8 V (assumed lowest usual forward voltage by colour (red), DRV-18 default)
                            D3 forward voltage = 1.8 V (assumed lowest usual forward voltage by colour (red), DRV-18 default)
                            fix: a higher rail with a transistor that switches the LED, a colour with a lower forward voltage, or a boosting LED driver
                            input in1:f6ff87376dc74e39
  error      DRV-18 #kbw    D5 needs 3.2 V forward, but U1.3 on +2V5 gives at most 2.5 V: it never lights, or only faintly
                            part D5
                            related: net +2V5, pin U1.3
                            U1.3 on +2V5 voltage = 2.5 V (derived voltage from the net name)
                            D5 forward voltage = 3.2 V (150060BS75000 electrical and optical properties p. 2, at 20 mA) (partdb builtin:wurth/wl-smcw.toml 150060BS75000)
                            fix: a higher rail with a transistor that switches the LED, a colour with a lower forward voltage, or a boosting LED driver
                            input in1:aa5a603232340c1a
```

DRV-18 also fires on the test schematics of other checks: `drv-17_led_resistor`.

<!-- berc:generated-end -->

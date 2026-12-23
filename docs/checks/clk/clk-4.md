# `CLK-4` Crystal pins used as IO: warn about low drive strength

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-12 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin functions, part data, signal following.

<!-- berc:facts-end -->

**Looks at.** The microcontroller pins with a crystal function that are used as an IO, and the pins that the part database marks as no current source. For each, the LEDs and pull-ups on its net, and the current that the datasheet lets it sink.

**What it catches.** Oscillator pins (OSC32_IN/OUT, PC14/PC15, XIN/XOUT) used as GPIO for a load that needs current or speed.

**Why it matters.** On STM32 the LSE pins and PC13 sit in the backup (VBAT) domain, supplied through a switch that limits them to 3 mA and low speed even with VDD present (AN4899 §6.8). Toggling PC13 also disturbs the LSE (AN2867 §7.4). An LED or a fast signal on these pins gives a weak level and a drifting RTC.

**Example.** An LED at 10 mA on PC14 because the board has no 32 kHz crystal: the LED is dim, and the pin's supply switch is overloaded.

**How to check.** Pins with an oscillator function (`NET-12`) used as GPIO; two loads are findings:

- An LED that the pin has to supply, where the datasheet rules the pin out as a current source.
- An LED, or a pull-up on a line that the pin drives into an input, that makes the pin sink more than its datasheet allows.

The LED current uses the forward voltage from the part database. Without it, the highest usual one for the LED's colour gives a low estimate of the current. Above the pin's absolute maximum, `LOGIC-6` speaks. Fast signals on these pins are not checked, because the schematic does not show how fast a line toggles.

The forward voltages by colour are chosen values, at the high end of common indicator LEDs.

**Fix.** Use these pins for slow inputs; move LEDs and fast signals elsewhere.

**References.** AN4899 §6.8; AN2867 §7.4.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CLK-4"]`, or for one run with `--set CLK-4.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CLK-4.red_forward` | 2.2 V | the highest usual forward voltage of a red, orange, amber or yellow LED without part data |
| `CLK-4.green_forward` | 3.3 V | the highest usual forward voltage of a green LED without part data |
| `CLK-4.blue_forward` | 3.5 V | the highest usual forward voltage of a blue or white LED, or one of no stated colour, without part data |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-4` reports on it.

### `clk-4_crystal_pin_loads`

<div class="berc-sheet" markdown>
![The test schematic clk-4_crystal_pin_loads](../../assets/schematics/clk-4_crystal_pin_loads.svg#only-light){ width="1475" }
![The test schematic clk-4_crystal_pin_loads](../../assets/schematics/clk-4_crystal_pin_loads-dark.svg#only-dark){ width="1475" }
</div>

```text
  warning    CLK-4 #dvd     U1.2 PC13 supplies LED D1, but its datasheet rules the pin out as a current source
                            part D1, pin U1.2
                            related: part R1
                            U1.2 PC13 as a current source = not allowed (DS5792 table 7 and table 8 p. 43, table 46 p. 89, output driving current p. 91, pinout note 5 p. 37; RM0008 section 9.1.1 p. 160) (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            fix: move the LED to another pin; use this one for a slow input or a light logic load
  warning    CLK-4 #bk2     U1.3 PC14 sinks about 11 mA from /+3V3 through D2 and R2, more than the 3 mA that this pin gives (estimate)
                            part D2, part R2, pin U1.3
                            related: net /+3V3
                            U1.3 PC14 sink current = 3 mA (DS5792 table 7 and table 8 p. 43, table 46 p. 89, output driving current p. 91, pinout note 5 p. 37; RM0008 section 9.1.1 p. 160) (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            D2 forward voltage = 2.2 V (assumed highest usual forward voltage by colour (red), CLK-4 default)
                            fix: move the load to another pin, or a larger resistor
                            input in1:c980efda878b1fad
  warning    CLK-4 #j2z     U1.4 PC15 sinks about 10 mA from /+3V3 through R3, more than the 3 mA that this pin gives
                            part R3, pin U1.4
                            related: net /+3V3
                            U1.4 PC15 sink current = 3 mA (DS5792 table 7 and table 8 p. 43, table 46 p. 89, output driving current p. 91, pinout note 5 p. 37; RM0008 section 9.1.1 p. 160) (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            fix: move the load to another pin, or a larger resistor
                            input in1:cdcd696c35703337
```

<!-- berc:generated-end -->

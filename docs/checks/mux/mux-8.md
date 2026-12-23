# `MUX-8` 5 V net on a pin that is not 5 V tolerant where the part has tolerant (FT) pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-12 |

**Missing:** a GPIO held high only by a pull-up or rail.

**Data it needs:** graph, part classes, rail voltages, pin roles, pin functions, part data, signal following. **Folds in:** [`LVL-10`](../lvl/lvl-10.md).

<!-- berc:facts-end -->

**Looks at.** The absolute maximum of each microcontroller pin from the part database, against the highest level on its net: an output of another part, pull-ups, a divider, or a rail on the pin itself. Then the unused pins of the same part that take this level.

**What it catches.** A net at 5 V (a 5 V UART, a 5 V-pulled open-drain line, a VBUS sense) on a pin that is not 5 V tolerant, while the same part has tolerant pins with the needed function.

**Why it matters.** STM32 pin tolerance varies per pin: the datasheet's pin table marks each with its structure (FT, FT_a, FT_f, FT_c, TT ...), and the absolute maximum follows from it (STM32G0B1 Tables 11, 12, 21). Tolerance holds only in input mode, only with VDD present, and only with no analog function active (AN4899 §5.2.2, §6.3). Moving the signal to a tolerant pin is often free; adding a translator is not.

**Example.** A 5 V-pulled open-drain fault line from a motor driver on PA4 of an STM32G0B1: PA4 is the one TT_a pin of the package, 3.6 V tolerant, while every neighbouring pin is FT (STM32G0B1 Tables 11, 12). Moving the line one pin over removes the problem.

**How to check.** For nets at 5 V (`NET-5`) on controller pins, look up the pin's absolute maximum. If the level is above it and an unused pin takes the level, the finding names up to three such pins. It then stands in for the finding of `LVL-10` on the same line. If an alternate function is chosen for the pin, the other pin must have it too. Pins with a reset, boot or debug function are not offered.

A resistor or a clamp diode that limits the current counts as in `LVL-10`; `own_clamp_current` and `clamp_resistor` are chosen values. Where no unused pin takes the level, this check says nothing. A part without pin limits in the part database is not checked.

**Fix.** Move to an FT pin, keep it in input mode, and never let the 5 V appear while the MCU is unpowered; otherwise a translator or divider.

**References.** STM32G0B1 Tables 11, 12, 21; AN4899 §5.2.2, §6.3.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."MUX-8"]`, or for one run with `--set MUX-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `MUX-8.own_clamp_current` | 0.001 A | the current through a series resistor or divider that an input's own clamp diode takes without a finding |
| `MUX-8.clamp_resistor` | 100 ohm | the least series resistance in front of a clamp diode on the board |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only MUX-8` reports on it.

### `mux-8_tolerant_pins`

<div class="berc-sheet" markdown>
![The test schematic mux-8_tolerant_pins](../../assets/schematics/mux-8_tolerant_pins.svg#only-light){ width="1695" }
![The test schematic mux-8_tolerant_pins](../../assets/schematics/mux-8_tolerant_pins-dark.svg#only-dark){ width="1695" }
</div>

```text
  error      MUX-8 #s3q     /+5V puts 5 V on U1.20 (PA4) and U1.22 (PA6), above the absolute maximum of 4 V, while U1.34 (PB13) and U1.35 (PB14) would take it and are free
                            net /+5V, net /FAULT, part U1
                            related: net /+3V3, pin U1.20, pin U1.22, pin U1.34, pin U1.35
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            U1.20 supply = /+3V3 (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            U1.20 absolute maximum = 4 V (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            fix: move the signal to a pin that takes the voltage, and use that pin as a digital input or open drain without its internal pull
                            input in1:5a5e0b7ef766be7c
  error      MUX-8 #xtb     U5 on /+5V puts 5 V on U1.21 (PA5), above the absolute maximum of 4 V, while U1.34 (PB13) and U1.35 (PB14) would take it and are free (also LVL-10)
                            net /ENCODER, part U1, part U5
                            related: net /+3V3, net /+5V, pin U1.21, pin U1.34, pin U1.35
                            /+3V3 voltage = 3.3 V (derived voltage from the net name)
                            /+5V voltage = 5 V (derived voltage from the net name)
                            U5.4 supply = /+5V (derived the part's only supply)
                            U1.21 supply = /+3V3 (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            U1.21 absolute maximum = 4 V (partdb builtin:st/stm32f103xc-xe.toml STM32F103xC/xD/xE)
                            fix: move the signal to a pin that takes the voltage, and use that pin as a digital input or open drain without its internal pull
                            input in1:5a5e0b7ef766be7c
```

<!-- berc:generated-end -->

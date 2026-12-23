# `ANA-2` Sensitive pins next to high-speed pins on a part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-12 |

**Missing:** data buses, PWM, UART, crystals, switching nodes, diagonal balls.

**Data it needs:** graph, part classes, values, rails, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** Pin and ball numbers, the package in the footprint name, clock pins, and the source resistance and capacitance at the pins that may be ADC inputs.

**What it catches.** An ADC input or other high-impedance analog pin whose neighbour by pin number (or ball, on a BGA) carries a clock, a fast edge or a switching node: SPI clock, PWM, a UART at high rate, a crystal output.

**Why it matters.** Adjacent pins and the tracks that leave them are coupled by a few hundred fF to a few pF. Every edge on the neighbour injects a charge into the high-impedance node; the ADC sees spikes or an offset that correlates with the digital activity, and no amount of filtering behind the pin removes what couples in at the pin.

**Example.** On an STM32G0B1 in LQFP48, an INA181 output goes to PB0, pin 19, between PA7 (pin 18) and PB1 (pin 20). With a fast signal on PB1, such as a UART or SPI line, the current reading picks up its edges; with a button ladder on PA7 that neighbour is quiet.

**How to check.** For each analog input on an op-amp behind a resistor, or on a divider from a rail, take the resistance the pin sees (`min_source`, 1 kΩ) and the capacitance at the pin (below `quiet_capacitance`, 1 nF). Then look at the pins beside it: the next numbers on the same side of the package, or the balls above, below, left and right. A clock output, a clock input or an SPI clock on one of them, at most `max_series` (100 Ω) away, is a finding. Data buses, PWM, UARTs, crystals, switching nodes and diagonal balls are for the reviewer.

The defaults of `min_source`, `quiet_capacitance`, and `max_series` are chosen values, not datasheet figures.

**Fix.** Swap pins so the analog input has quiet neighbours (a ground, a static GPIO, another slow analog signal), slow the edges of the neighbour, or route the two apart right at the package.

**References.** AN2834 §3.2.11 (I/O pin crosstalk), §4.2.11 (minimizing I/O pin crosstalk); MT-031 "Treat the ADC digital outputs with care".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-2"]`, or for one run with `--set ANA-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-2.min_source` | 1000 ohm | the least source resistance of an analog input that a clock beside it disturbs |
| `ANA-2.quiet_capacitance` | 0.000000001 F | the least capacitance at the pin that takes up what a neighbour couples in |
| `ANA-2.max_series` | 100 ohm | the most resistance in series with a clock that still has its edges |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-2` reports on it.

### `ana-2_clock_beside_analog`

<div class="berc-sheet" markdown>
![The test schematic ana-2_clock_beside_analog](../../assets/schematics/ana-2_clock_beside_analog.svg#only-light){ width="2768" }
![The test schematic ana-2_clock_beside_analog](../../assets/schematics/ana-2_clock_beside_analog-dark.svg#only-dark){ width="2768" }
</div>

```text
  warning    ANA-2 #k47     the clock /CLK_B is on PB0 of U1, right beside the analog input PA7 (/AMP_A, 10 kΩ), a pin with less than 1 nF to hold the level: each edge couples into the reading (estimate)
                            net /CLK_B, part U1
                            related: net /AMP_A, pin U1.17, pin U1.18
                            /CLK_B use = clock (derived pin name `OUT` on a oscillator)
                            U1.17 use = analog input (assumed an analog level on a pin with an ADC input is read by the ADC)
                            fix: another pin for one of the two, or a capacitor of 1 nF or more to ground right at the analog pin
                            input in1:a20c005b9a79568b
  warning    ANA-2 #zrq     the clock /SCK is on PA5 of U1, right beside the analog input PA6 (/SENSE_A, 50 kΩ), a pin with less than 1 nF to hold the level: each edge couples into the reading (estimate)
                            net /SCK, part U1
                            related: net /SENSE_A, pin U1.15, pin U1.16
                            /SCK use = clock (derived clock pin of a part with an SPI chip select)
                            U1.16 use = analog input (assumed an analog level on a pin with an ADC input is read by the ADC)
                            fix: another pin for one of the two, or a capacitor of 1 nF or more to ground right at the analog pin
                            input in1:0ab58484694b3c5a
```

<!-- berc:generated-end -->

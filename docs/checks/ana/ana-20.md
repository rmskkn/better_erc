# `ANA-20` Analog input above VDDA + 0.3 V, also on a 5 V-tolerant pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, NET-12, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, part data, signal following. **Folds in:** [`LVL-10`](../lvl/lvl-10.md), [`ANA-13`](ana-13.md).

<!-- berc:facts-end -->

**Looks at.** The ADC pins of the MCUs and the analog inputs of converters, the highest voltage that the rails, the resistors and the op-amps on their nets give, clamp diodes, and the rating of the analog input in the part data.

**What it catches.** An analog input, such as an ADC pin of an MCU, that can see more than its analog limit (VDDA + 0.3 V, IOVDD + 10 %, or a fixed limit), trusted because the pin is listed as 5 V tolerant.

**Why it matters.** "5 V tolerant" describes the digital input buffer, with the pull resistors off. Once the pin is switched to the analog mux, the analog switch has its own protection and the limit drops; above it current flows into the supply, the reading is wrong, and the injection disturbs the neighbouring channels. The datasheet says so in a footnote, not in the pin table.

**Example.** STM32G0B1 FT_a pins take VDD + 4 V as digital inputs, but "when an FT_a pin is used by an analog peripheral such as ADC, the maximum VIN is 4 V" (DS13560 Table 21, note 3). On the RP2350 the plain GPIOs are fault tolerant up to 5.5 V, while the ADC pins (GPIO40-47 on QFN-80) are a different pin type, and the ADC input must not exceed IOVDD + 10 %; above IOVDD current leaks through the ESD diodes.

**How to check.** For each pin used as an analog input (`NET-12`), the maximum voltage on its net (`NET-5`, `CFG-2`) against the analog limit from the part data (`NET-7`), not its digital tolerance. For an MCU the limit is `adc_in_max`, for any other part the absolute maximum of the pin. Without the figure the check is quiet.

- An op-amp's output counts as its supply, which makes the finding an estimate. A follower of a known voltage counts as that voltage.
- A diode to a rail or a Zener diode excuses the level, with at least 100 Ω before it (`clamp_resistor`).
- A limit relative to the supply means that the input has a clamp diode of its own. Resistors that keep its current to 1 mA (`own_clamp_current`) excuse the level then. A fixed limit in volts has no such excuse.

An input over the ADC's full scale but inside its rating is `ANA-13`'s, whose page has the table of which check reports what. The inputs of op-amps and comparators are `ANA-8`'s, and logic inputs are `LVL-10`'s.

The defaults of `own_clamp_current` and `clamp_resistor` are chosen values, not datasheet figures.

**Fix.** Scale or clamp the signal into the analog range (`ANA-13`), with a series resistor to limit injection.

**References.** DS13560 Table 21 (voltage characteristics, note 3); RP2350 §12.4 (maximum ADC input voltage set by IOVDD), §14.8.2.1 (pin types: fault tolerant digital), §14.8.2.2 Table 1674 (ADC GPIOs are not of the FT type); AN2834 §3.2.9 (injection current effect).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-20"]`, or for one run with `--set ANA-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-20.own_clamp_current` | 0.001 A | the current from the resistors on the net that an input's own clamp diode may take |
| `ANA-20.clamp_resistor` | 100 ohm | the least resistance in front of a clamp diode on the board |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-20` reports on it.

### `ana-20_analog_input_rating`

<div class="berc-sheet" markdown>
![The test schematic ana-20_analog_input_rating](../../assets/schematics/ana-20_analog_input_rating.svg#only-light){ width="2713" }
![The test schematic ana-20_analog_input_rating](../../assets/schematics/ana-20_analog_input_rating-dark.svg#only-dark){ width="2713" }
</div>

```text
  error      ANA-20 #r0z    +5V puts 5 V on U1.17 (PA6), above the 4 V that the pin stands as an analog input
                            net +5V, part U1
                            related: pin U1.17
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            U1.17 use = analog input (derived alternate function `PA6/ADC1_IN6` chosen)
                            U1 analog input maximum = 4 V (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            fix: a divider into the ADC's range, or a series resistor and a clamp diode to its supply
                            input in1:d44c7a03b480f6ed
  error      ANA-20 #erz    U2 on +5V can put 5 V on U1.12 (PA1), above the 4 V that the pin stands as an analog input (estimate)
                            net /AMP_OUT, part U1, part U2
                            related: net +5V, pin U1.12, pin U2.4
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            U2.4 highest level = its supply (assumed an op-amp's output reaches its supply)
                            U1.12 use = analog input (assumed an analog level on a pin with an ADC input is read by the ADC)
                            U1 analog input maximum = 4 V (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            fix: a divider into the ADC's range, or a series resistor and a clamp diode to its supply
                            input in1:d44c7a03b480f6ed
  error      ANA-20 #1zv    +12V puts 6 V on U1.11 (PA0), above the 4 V that the pin stands as an analog input
                            net /STIFF, part U1
                            related: net +12V, pin U1.11
                            +12V highest voltage = 12 V (derived voltage from the net name)
                            U1.11 use = analog input (derived alternate function `PA0/ADC1_IN0` chosen)
                            U1 analog input maximum = 4 V (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            fix: a divider into the ADC's range, or a series resistor and a clamp diode to its supply
                            input in1:04f5b819ca547bb5
  error      ANA-20 #960    +12V puts 6 V on U1.18 (PA7), above the 4 V that the pin stands as an analog input (estimate)
                            net /UNSCALED, part U1
                            related: net +12V, pin U1.18
                            +12V highest voltage = 12 V (derived voltage from the net name)
                            U1.18 use = analog input (assumed an analog level on a pin with an ADC input is read by the ADC)
                            U1 analog input maximum = 4 V (partdb builtin:st/stm32g0c1.toml STM32G0C1)
                            fix: a divider into the ADC's range, or a series resistor and a clamp diode to its supply
                            input in1:04f5b819ca547bb5
```

<!-- berc:generated-end -->

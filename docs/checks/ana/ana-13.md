# `ANA-13` ADC input range exceeded without scaling

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-12, RPT-6, CFG-2 |

**Data it needs:** graph, part classes, values, rail voltages, pin roles, pin functions, signal following. **Folds in:** [`LVL-10`](../lvl/lvl-10.md).

<!-- berc:facts-end -->

**Looks at.** The ADC pins of the MCUs, the highest voltage that the rails, the resistors and the op-amp followers on their nets give, and the voltage on the ADC's reference pin.

**What it catches.** A signal whose maximum is above the ADC's full scale (its reference, or VDDA) reaching an ADC pin directly or through a divider that does not bring it under.

**Why it matters.** Above full scale the ADC saturates, so the top of the range is lost; above the pin's rating the clamp diodes conduct, the input injects current into the neighbouring channels (`ANA-20`), and the reference and supply rise with it. A 5 V sensor on a 3.3 V MCU is the classic case, often hidden behind a module or connector whose level nobody wrote down.

**Example.** A 0-5 V sensor output with a 10 kΩ / 33 kΩ divider into an STM32: 3.84 V at the pin, which it survives, but everything above 4.3 V at the sensor reads as the 3.3 V full scale. A USB PD VBUS sense with a 10 kΩ / 1.62 kΩ divider is sized right: × 0.139 gives 2.79 V at 20 V and reaches the 3.3 V full scale only above 23.7 V.

**How to check.** For each ADC pin, the maximum voltage of the net it is on: rail voltages from the power structure (`NET-5`), divider ratios (`RPT-6`), and the ranges of nets from the project file (`CFG-2`). Compare it with the voltage on the ADC's reference pin (VREF+, else VDDA or AVDD), with 5 % to spare (`margin`).

State the range of a signal that comes from a connector under `[nets]`, as its highest voltage is not in the schematic:

```toml
[nets."/LINE"]
voltage = { min = 0, max = 10 }
```

One fault gives one finding, from one of three checks:

| Level at the pin | Check |
|---|---|
| A logic output or a pull-up into a logic input | `LVL-10` |
| Above the rating of the analog input in the part data, with nothing that takes the excess | `ANA-20` |
| Above the full scale, and not above the rating or the rating is not known | `ANA-13` |

These cases are left out: a net that anything but resistors or an op-amp follower may drive, an op-amp that reaches the level only in overload, and a net with a clamp diode, which clips on purpose. A pin whose ADC function the schematic does not choose gives an estimate.

The defaults of `margin` and `clamp_resistor` are chosen values, not datasheet figures.

**Fix.** A divider (with the source impedance of `ANA-1` in mind), an op-amp scaling stage, or an external reference that covers the range.

**References.** AN2834 §3.2.6 and §4.2.5 (matching the ADC range to the signal amplitude); DS13560 Table 21 (VIN); AoE3 chapter 13.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-13"]`, or for one run with `--set ANA-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-13.margin` | 0.05 | how far the highest voltage may be above the full scale, as a fraction of it |
| `ANA-13.clamp_resistor` | 100 ohm | the least resistance in front of a diode that clips the signal on purpose |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-13` reports on it.

### `ana-13_adc_full_scale`

<div class="berc-sheet" markdown>
![The test schematic ana-13_adc_full_scale](../../assets/schematics/ana-13_adc_full_scale.svg#only-light){ width="2410" }
![The test schematic ana-13_adc_full_scale](../../assets/schematics/ana-13_adc_full_scale-dark.svg#only-dark){ width="2410" }
</div>

```text
  error      ANA-13 #63w    U2 following +5V can put 3.837 V on U1.17 (PA6), above the ADC's full scale of 3.3 V (U1.5 on +3V3) (estimate)
                            net /FOLLOWED, part U1, part U2
                            related: net +3V3, net +5V, pin U1.5, pin U1.17, pin U2.4
                            +5V highest voltage = 5 V (derived voltage from the net name)
                            U1.17 use = analog input (assumed an analog level on a pin with an ADC input is read by the ADC)
                            U1 ADC full scale = 3.3 V (derived voltage from the net name)
                            fix: a divider that brings the highest voltage under the reference, or a higher reference
                            input in1:3eb831f05c629eb2
  error      ANA-13 #gcw    /LINE puts 5 V on U1.12 (PA1), above the ADC's full scale of 3.3 V (U1.5 on +3V3)
                            net /HALF_LINE, part U1
                            related: net +3V3, net /LINE, pin U1.5, pin U1.12
                            /LINE highest voltage = 10 V (project ana-13_adc_full_scale.berc.toml nets."/LINE".voltage)
                            U1.12 use = analog input (derived alternate function `PA1/ADC1_IN1` chosen)
                            U1 ADC full scale = 3.3 V (derived voltage from the net name)
                            fix: a divider that brings the highest voltage under the reference, or a higher reference
                            input in1:78b585c8dfec4fbc
  error      ANA-13 #w08    +12V puts 6 V on U1.11 (PA0), above the ADC's full scale of 3.3 V (U1.5 on +3V3)
                            net /UNSCALED, part U1
                            related: net +3V3, net +12V, pin U1.5, pin U1.11
                            +12V highest voltage = 12 V (derived voltage from the net name)
                            U1.11 use = analog input (derived alternate function `PA0/ADC1_IN0` chosen)
                            U1 ADC full scale = 3.3 V (derived voltage from the net name)
                            fix: a divider that brings the highest voltage under the reference, or a higher reference
                            input in1:61cc7d71ca3f8113
```

ANA-13 also fires on the test schematics of other checks: `ana-20_analog_input_rating`.

<!-- berc:generated-end -->

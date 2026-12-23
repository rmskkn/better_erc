# `ANA-18` No anti-aliasing filter before an ADC

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-12 |

**Missing:** motors and RF as noise sources; the corner frequency of existing filters.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, project file: connectors.cable_length.

<!-- berc:facts-end -->

**Looks at.** Connectors with a long cable (`cable_length` in `berc.toml`), and the way of their signals through series parts and op-amps to an ADC input.

**What it catches.** An ADC input that reads the signal of a long cable with no low-pass filter in front of it. The outputs of current-sense amplifiers are `ANA-3`'s.

**Why it matters.** A sampled system folds every frequency above half the sample rate back into the band below it. Ripple at 100 kHz sampled at 10 kHz does not average out: it appears as a slow wander or a fixed offset, depending on the beat frequency, and no digital filter after the ADC can tell it from the signal.

**Example.** A motor current sampled at 1 kHz from a shunt amplifier while the bridge switches at 20 kHz: the reading wobbles at a few hertz from the beat of the PWM against the sampling clock. An RC at 300 Hz in front of the ADC, or sampling synchronised to the PWM, removes it.

**How to check.** From each contact of a connector whose stated cable is at least `cable_min` (1 m), follow series resistors, inductors and ferrites and pass op-amps from input to output. Report the ADC inputs reached when no net of the way has a capacitor. An MCU pin counts when the schematic says that it is an analog input, or when an op-amp drives it. Other noisy sources (a motor, a sensor with RF pickup) and the corner frequency of a filter that is there are not judged.

The default of `cable_min` is a chosen value, not a datasheet figure.

**Fix.** An RC (or an active filter) with its corner below half the sample rate, sized for the attenuation needed at the noise frequency; synchronise sampling to known switching where possible.

**References.** MT-002 "Baseband antialiasing filters"; AN2834 §4.2.3 (analog-input signal noise elimination); Wikipedia, Anti-aliasing filter; AoE3 chapter 13.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-18"]`, or for one run with `--set ANA-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-18.cable_min` | 1 m | the cable length from which it picks up noise worth a filter |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-18` reports on it.

### `ana-18_cable_filters`

<div class="berc-sheet" markdown>
![The test schematic ana-18_cable_filters](../../assets/schematics/ana-18_cable_filters.svg#only-light){ width="2248" }
![The test schematic ana-18_cable_filters](../../assets/schematics/ana-18_cable_filters-dark.svg#only-dark){ width="2248" }
</div>

```text
  suggestion ANA-18 #7q4    the signal of J1 reaches U1.1 (AIN0) and U1.2 (AIN1) through U2 with no capacitor on the way: the noise that 3 m of cable picks up above half the sample rate folds into the reading
                            part J1, pin U1.1, pin U1.2
                            related: net /SENSOR_A, net /SENSOR_B, part U2
                            J1 cable length = 3 m (project ana-18_cable_filters.berc.toml connectors.J1.cable_length)
                            long cable = 1 m (derived ANA-18 default)
                            fix: an RC in front of the ADC with its corner below half the sample rate
                            input in1:de07300df5e8470f
```

<!-- berc:generated-end -->

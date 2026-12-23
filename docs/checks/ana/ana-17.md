# `ANA-17` Sensor divider and ADC reference on different sources

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-12, IMP-9 |

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, pin functions, signal following.

<!-- berc:facts-end -->

**Looks at.** Thermistor dividers and potentiometers between one rail and ground, the ADC input that reads them directly or through series parts and analog switches, and the net of that ADC's reference pin (`VREF+`, `ADC_AVDD` or `VDDA` on a microcontroller, the reference input of an ADC).

**What it catches.** A sensor fed from one rail while the ADC that reads it measures against another.

**Why it matters.** A divider's output is a fraction of its excitation; an ADC reports the input as a fraction of its reference. When both are the same voltage the rail drops out and only the ratio is measured (ratiometric). When they are different, every percent the rail moves becomes a percent of error: a 3.3 V regulator with 2 % tolerance and ripple is a 2 % error on a temperature that should be exact.

**Example.** A thermistor divider on the 3.3 V rail, read by an ADC with a 2.5 V reference IC: when the 3.3 V rail drops by 2 %, the reading drops by 2 %, and the firmware sees a temperature change that did not happen. With the divider on the 2.5 V reference, the reading depends only on the ratio of the two resistances.

**How to check.** Compare the rail at the end of the divider with the net at the ADC's reference pin. The two count as one source when only ferrites, windings, load switches or a filter of up to 100 Ω are between them. Sensors behind a connector and signals with an absolute voltage, such as a divided supply, are not checked. A finding can be ignored when the firmware also measures the sensor's rail.

The default of `max_filter` is a chosen value, not a datasheet figure.

**Fix.** Feed the sensor from the ADC's reference, with a buffer if the reference cannot supply the current, or measure the sensor's rail on a second channel.

**References.** SBAA275 §1.4 (ratiometric measurements); AN2834 §3.2.2 (reference voltage / power supply regulation); RP2350 §6.1.5 (ADC supply ADC_AVDD).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ANA-17"]`, or for one run with `--set ANA-17.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ANA-17.max_filter` | 100 ohm | the most resistance of a filter between the sensor's supply and the reference pin |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ANA-17` reports on it.

### `ana-17_ratiometric_sensors`

<div class="berc-sheet" markdown>
![The test schematic ana-17_ratiometric_sensors](../../assets/schematics/ana-17_ratiometric_sensors.svg#only-light){ width="2550" }
![The test schematic ana-17_ratiometric_sensors](../../assets/schematics/ana-17_ratiometric_sensors-dark.svg#only-dark){ width="2550" }
</div>

```text
  suggestion ANA-17 #cjm    the potentiometer RV1 is fed from +3V3, and U1.12 (PA1) measures it against +2V5: a change between the two reads as a change of the sensor
                            part RV1, pin U1.12
                            related: net +2V5, net +3V3, pin U1.5
                            RV1 class = potentiometer (derived class from the library symbol)
                            fix: feed the sensor from +2V5, buffered if the reference cannot give the current, or measure +3V3 too
  suggestion ANA-17 #7tk    the thermistor TH1 is fed from +3V3, and U1.11 (PA0) measures it against +2V5: a change between the two reads as a change of the sensor
                            part TH1, pin U1.11
                            related: net +2V5, net +3V3, part R1, pin U1.5
                            TH1 class = thermistor (derived class from the library symbol)
                            fix: feed the sensor from +2V5, buffered if the reference cannot give the current, or measure +3V3 too
  suggestion ANA-17 #t0c    the thermistor TH3 is fed from +3V3, and U1.14 (PA3) measures it against +2V5: a change between the two reads as a change of the sensor
                            part TH3, pin U1.14
                            related: net +2V5, net +3V3, part R3, pin U1.5
                            TH3 class = thermistor (derived class from the library symbol)
                            fix: feed the sensor from +2V5, buffered if the reference cannot give the current, or measure +3V3 too
```

<!-- berc:generated-end -->

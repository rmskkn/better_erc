# `PAS-28` NTC thermistor biased so its self-heating exceeds the measurement's accuracy

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, CFG-5, RPT-6 |

**Missing:** a bias from a current source or a switched one.

**Data it needs:** graph, part classes, values, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** The thermistor's bias resistor, the voltage across both, its dissipation constant and B value, the project's ambient temperatures.

**What it catches.** An NTC thermistor in a measuring divider whose dissipation at the operating point, divided by its dissipation constant, warms it by more than the temperature accuracy the design needs.

**Why it matters.** Every thermistor heats itself: the error is `P / δ`, with δ from about 1 to 2 mW/K for small chips to 7 mW/K for leaded parts in still air (Vishay NTCLE100). A 10 kΩ NTC on 3.3 V with a 10 kΩ partner dissipates 0.27 mW at 25 °C: a few tenths of a kelvin for a chip, worse with lower values or higher voltages, and worst in still air or on an insulated board.

**Example.** A 1 kΩ NTC chip in a divider from 5 V for a battery temperature sense: over 1 K of self-heating, so the charger reads the battery warmer than it is.

**How to check.** For NTCs in a divider (`RPT-6`), compute the power at the expected temperature range's ends and the error `P / δ`; report above the budget (the project's or a default of 0.5 K).

better_erc (`erc_checks/src/pas/pas_28.rs`) takes the NTC thermistors that sit between a rail or ground and one or more resistors of known value to other rails or grounds, with known voltages on all of them; a resistor across the thermistor counts. The power is that at 25 °C; with `intent.ambient` in the project file and a known B value it is the highest in that range, which is at one of its ends or where the thermistor's resistance equals the bias resistor's. The dissipation constant comes from the order code; a chip up to 0805 without one is taken at 1 mW/K (`chip_dissipation`) and the finding is an estimate, other parts are not judged. It reports a self-heating above 0.5 K (`error_max`). A thermistor biased by a current source or by a switched pin is not judged.

The defaults of `error_max` and `chip_dissipation` are chosen values: no source states them.

**Fix.** A higher NTC and partner resistance, a lower bias voltage, or bias only while measuring.

**References.** V-NTC.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-28"]`, or for one run with `--set PAS-28.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-28.error_max` | 0.5 K | how much warmer than its surroundings a thermistor may make itself |
| `PAS-28.chip_dissipation` | 0.001 W/K | the dissipation constant of a chip thermistor up to case 0805 for which no source states one |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-28` reports on it.

### `pas-28_ntc_self_heating`

<div class="berc-sheet" markdown>
![The test schematic pas-28_ntc_self_heating](../../assets/schematics/pas-28_ntc_self_heating.svg#only-light){ width="2132" }
![The test schematic pas-28_ntc_self_heating](../../assets/schematics/pas-28_ntc_self_heating-dark.svg#only-dark){ width="2132" }
</div>

```text
  warning    PAS-28 #00m    TH1 (1 kΩ) divides 5 V of +5V with R1 (1 kΩ): at 25 °C it turns 6.25 mW into heat, which at 1 mW/K makes it 6.2 K warmer than what it measures, more than 0.5 K (estimate)
                            part TH1
                            related: net +5V, part R1
                            +5V voltage = 5 V (derived voltage from the net name)
                            dissipation constant = 1 mW/K (assumed PAS-28.chip_dissipation)
                            error_max = 0.5 K (derived PAS-28 default)
                            fix: a thermistor and partner of higher resistance, a lower bias voltage, or bias only while measuring
                            input in1:08c6d669858c32f8
  warning    PAS-28 #jzx    TH2 (2.2 kΩ) divides 5 V of +5V with R2 (2.2 kΩ): at 25 °C it turns 2.84 mW into heat, which at 1 mW/K makes it 2.8 K warmer than what it measures, more than 0.5 K (estimate)
                            part TH2
                            related: net +5V, part R2
                            +5V voltage = 5 V (derived voltage from the net name)
                            dissipation constant = 1 mW/K (assumed PAS-28.chip_dissipation)
                            error_max = 0.5 K (derived PAS-28 default)
                            fix: a thermistor and partner of higher resistance, a lower bias voltage, or bias only while measuring
                            input in1:4dba38dfed964ccb
  warning    PAS-28 #vhk    TH6 (1 kΩ) divides 5 V of +5V with R6 and R7 (500 Ω together): at 25 °C it turns 2.78 mW into heat, which at 1 mW/K makes it 2.8 K warmer than what it measures, more than 0.5 K (estimate)
                            part TH6
                            related: net +5V, part R6, part R7
                            +5V voltage = 5 V (derived voltage from the net name)
                            dissipation constant = 1 mW/K (assumed PAS-28.chip_dissipation)
                            error_max = 0.5 K (derived PAS-28 default)
                            fix: a thermistor and partner of higher resistance, a lower bias voltage, or bias only while measuring
                            input in1:b153396be9981591
```

<!-- berc:generated-end -->

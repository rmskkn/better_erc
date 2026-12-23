# `RATE-28` Inductor RMS current above its thermal rating, or temperature rise beyond its maximum

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-2, CFG-5, CFG-7, RPT-3 |

**Missing:** ripple current and core loss.

**Data it needs:** graph, part classes, rail voltages, pin roles, signal following, passive technology, project file: nets.current. **Folds in:** [`RATE-15`](rate-15.md).

<!-- berc:facts-end -->

**Looks at.** The current through an inductor from the currents the project states, its heating current (Irms) with the temperature rise that defines it, its highest temperature, and the hottest ambient.

**What it catches.** A power inductor or choke whose RMS current is above its thermal current rating, or whose ambient plus temperature rise exceeds its maximum part temperature. Saturation is `RATE-15`'s.

**Why it matters.** Irms is not a limit but the current that heats the part by a stated rise (Coilcraft XAL: 20 K and 40 K from 25 °C; Würth: 40 K per IEC 62024-2; Vishay IHLP: about 40 K). The maximum part temperature includes that rise (XAL: 165 °C part temperature; IHLP: 125 °C). At 85 °C ambient a 40 K-rise rating already reaches 125 °C. Bead current ratings are thermal ratings too (Murata: at most 40 K rise).

**Example.** A 4 A Irms (40 K rise) inductor at 4 A in a 100 °C enclosure: 140 °C, above its 125 °C maximum.

**How to check.** The current is the stated `current` of the output rail for a step-down converter and of the rail for a filter inductor in series with a supply. In a step-up converter the inductor carries the output current times the output voltage over the lowest input voltage. The ripple current is left out, so the real RMS current is a little higher.

The heating current must be at least `derating.inductor_irms` (1.25, a chosen margin) times that current. With an `ambient` in the project file, the rise at the rated current times (I / Irms)² on top of the hottest ambient must also stay within the part's highest temperature. Each order code of the inductor is judged by itself. Core loss is not counted. Beads are left to [DEC-9](../dec/dec-9.md), and converters with several inductors at a switching node are left out.

**Fix.** A part with a higher Irms or maximum temperature, a larger case, or less current.

**References.** Keys of the [PAS page](../pas/index.md) reference list: CCXAL (Coilcraft XAL4000 datasheet, doc. 806, [coilcraft.com](https://www.coilcraft.com/getmedia/6adcb47d-8b55-416c-976e-1e22e0d2848c/xal4000.pdf)); WE-MAPI; VI34244; MUbead.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-28` reports on it.

### `rate-28_inductor_heating`

<div class="berc-sheet" markdown>
![The test schematic rate-28_inductor_heating](../../assets/schematics/rate-28_inductor_heating.svg#only-light){ width="2777" }
![The test schematic rate-28_inductor_heating](../../assets/schematics/rate-28_inductor_heating-dark.svg#only-dark){ width="2777" }
</div>

```text
  warning    RATE-28 #n6y   L1 carries the 2 A of +5V_A: L1 SRP7050TA-560M is rated for 1.6 A of heating current, less than 1.25 times that
                            part L1
                            related: net +5V_A
                            derating.inductor_irms = 1.25 (derived default derating.inductor_irms)
                            L1 SRP7050TA-560M heating current = 1.6 A (datasheet Bourns data sheet: SRP7050TA series, shielded power inductors, p. 1)
                            +5V_A current = 2 A (project rate-28_inductor_heating.berc.toml nets."+5V_A".current)
                            fix: an inductor with less DC resistance and a higher heating current, a larger case, or less current
                            input in1:50097f76200873d9
  warning    RATE-28 #yfd   L3 carries at least 2 A for the 1 A of +24V that U3 makes from +12V: L3 SRP7050TA-470M is rated for 1.9 A of heating current, less than 1.25 times that
                            part L3
                            related: net +12V, net +24V, part U3
                            derating.inductor_irms = 1.25 (derived default derating.inductor_irms)
                            +12V voltage = 12 V (derived voltage from the net name)
                            +24V voltage = 24 V (derived voltage from the net name)
                            L3 SRP7050TA-470M heating current = 1.9 A (datasheet Bourns data sheet: SRP7050TA series, shielded power inductors, p. 1)
                            +24V current = 1 A (project rate-28_inductor_heating.berc.toml nets."+24V".current)
                            fix: an inductor with less DC resistance and a higher heating current, a larger case, or less current
                            input in1:d8d08c44bde86001
  warning    RATE-28 #53b   L5 carries the 2 A of +12V_F: L5 SRP7050TA-680M is rated for 1.2 A of heating current, less than 1.25 times that
                            part L5
                            related: net +12V_F
                            derating.inductor_irms = 1.25 (derived default derating.inductor_irms)
                            L5 SRP7050TA-680M heating current = 1.2 A (datasheet Bourns data sheet: SRP7050TA series, shielded power inductors, p. 1)
                            +12V_F current = 2 A (project rate-28_inductor_heating.berc.toml nets."+12V_F".current)
                            fix: an inductor with less DC resistance and a higher heating current, a larger case, or less current
                            input in1:00646749b534ac79
```

RATE-28 also fires on the test schematics of other checks: `pas-39_thermal_ageing`.

<!-- berc:generated-end -->

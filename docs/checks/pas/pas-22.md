# `PAS-22` Precision resistor whose drift over temperature and life exceeds its role's budget

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-2, RPT-26 |

**Missing:** bridges.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** Each resistor's role, the technology, temperature coefficient, tolerance and load-life drift of every order code, the accuracy of the part it serves, the project's ambient temperatures.

**What it catches.** Resistors in roles where their value sets an accuracy (the RSET of a current-set regulator, a reference or feedback divider, gain resistors, bridge completion, ADC scaling) whose drift over the temperature range and over life is larger than the role allows; two resistors of one ratio with different technologies or TCRs. Tolerance alone is `BOM-16`'s.

**Why it matters.** Thick-film chips are ±100 to ±200 ppm/K and drift up to about 1 % in load life; thin film is ±5 to ±50 ppm/K and a tenth of the drift; foil better again. Over 100 K a 100 ppm/K part moves 1 %: more than a 0.1 % tolerance buys. The LT3045 datasheet: "the SET pin resistor can become the limiting factor in achieving high accuracy. Hence, it should be a precision resistor." In a ratio, matched TCRs cancel; mismatched ones add.

**Example.** An LT3045 with a 0.1 % thick-film RSET: precise at 25 °C, 1 % off at 85 °C.

**How to check.** For roles `SetResistor`, `FeedbackDivider`, `Gain`, `Bridge`, `AdcDivider`, compute the drift (`|TCR| × ΔT + stability`, and for a ratio the TCR difference) with `RPT-26` and compare with the budget (the project's figure, a datasheet constraint, else `passive_share` of the error of the part the network serves, from its spec: for an LT3045's RSET a quarter of the 2 % full-range SET current spread, 0.5 %; the introduction says how), over the board's `ambient` range (25 ± 30 °C with a note when it states none).

better_erc (`erc_checks/src/pas/pas_22.rs`) judges two cases. A resistor alone at a pin whose data states the current that it drives (`source_current`, such as the SET pin of an LT3045) may drift by `passive_share`, a quarter by default, of the spread of that current. And a feedback, reference or ADC input divider, or the gain network of an op-amp that an ADC reads, whose resistors differ in technology or in a stated temperature coefficient: their drifts, each by its share in the ratio, are added and compared with the same share of the regulator's feedback voltage error. Where that error is not known, the bound is what the resistors' own tolerances move the ratio by. Resistors of one technology and one coefficient are taken to drift together. A thick film part without a stated coefficient is taken at ±100 ppm/K (`thick_film_tcr`), and without `intent.ambient` in the project file the range is 25 ± 30 °C (`temperature_swing`); both make the finding an estimate. The drift over life counts where a source states it. A network with a tolerance above 1 % is left to `BOM-16`, one of two grades to `PAS-40`. Bridges are not judged.

The defaults of `passive_share` and `temperature_swing` are chosen values: no source states them.

**Fix.** Thin-film or foil parts, matched networks for ratios (ratio TCR of a few ppm/K), or the same technology and series for both resistors of a ratio.

**References.** LT3045 p. 15; V-BASICS (TCR and stability by technology); V-CRCW and V-TNPW (load-life drift); V-ACAS (tracking).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-22"]`, or for one run with `--set PAS-22.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-22.passive_share` | 25 % | the share of its own error that the resistors around a part may add |
| `PAS-22.temperature_swing` | 30 K | how far the board goes from 25 °C when the project states no ambient temperatures |
| `PAS-22.thick_film_tcr` | 100 ppm/K | the temperature coefficient of a thick film resistor for which no source states one |
| `PAS-22.tolerance_max` | 1 % | a divider or gain network with a wider tolerance than this is left to BOM-16 |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-22` reports on it.

### `pas-22_resistor_drift`

<div class="berc-sheet" markdown>
![The test schematic pas-22_resistor_drift](../../assets/schematics/pas-22_resistor_drift.svg#only-light){ width="2832" }
![The test schematic pas-22_resistor_drift](../../assets/schematics/pas-22_resistor_drift-dark.svg#only-dark){ width="2832" }
</div>

```text
  warning    PAS-22 #0tr    R1 (thick film, ±0.1 %, about ±100 ppm/K) is the setting resistor of U1: it moves by up to 0.6 % between -20 and 85 °C, more than the 0.5 % that the ±2 % of the set current of U1 leaves the resistors (estimate)
                            part R1
                            related: part U1, pin U1.4
                            ambient = -20 to 85 °C (project pas-22_resistor_drift.berc.toml intent.ambient)
                            R1 temperature coefficient = ±100 ppm/K (assumed PAS-22.thick_film_tcr)
                            error of the set current = ±2 % (datasheet LT3045 p. 3, SET pin current over temperature)
                            passive_share = 25 % (derived PAS-22 default)
                            use of the resistors = setting resistor (assumed passive role: setting resistor)
                            fix: a thin film or foil resistor with a low temperature coefficient
                            input in1:21fd38cec6c67e80
  warning    PAS-22 #w2z    R9 (thin film, ±0.1 %, ±25 ppm/K) and R10 (thick film, ±0.1 %, about ±100 ppm/K) make the ADC input divider of U6 and do not drift alike: the reading moves by up to 0.56 % between -20 and 85 °C, more than the ±0.15 % that their tolerances give (estimate)
                            part R9, part R10
                            related: part U6, pin U6.3
                            ambient = -20 to 85 °C (project pas-22_resistor_drift.berc.toml intent.ambient)
                            R9 temperature coefficient = ±25 ppm/K (sch pas-22_resistor_drift.kicad_sch)
                            R10 temperature coefficient = ±100 ppm/K (assumed PAS-22.thick_film_tcr)
                            fix: resistors of one series, or a matched network
                            input in1:cf44969856f4532d
  warning    PAS-22 #vn5    R3 (thin film, ±0.5 %, ±25 ppm/K) and R4 (thick film, ±0.5 %, about ±100 ppm/K) make the feedback divider of U3 and do not drift alike: the output voltage moves by up to 0.57 % between -20 and 85 °C, more than the 0.45 % that the ±1.8 % of the feedback voltage of U3 leaves the resistors (estimate)
                            part R3, part R4
                            related: part U3, pin U3.4
                            ambient = -20 to 85 °C (project pas-22_resistor_drift.berc.toml intent.ambient)
                            R3 temperature coefficient = ±25 ppm/K (sch pas-22_resistor_drift.kicad_sch)
                            R4 temperature coefficient = ±100 ppm/K (assumed PAS-22.thick_film_tcr)
                            error of the feedback voltage = ±1.8 % (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            passive_share = 25 % (derived PAS-22 default)
                            fix: resistors of one series, or a matched network
                            input in1:22d633e1d7f9d91c
```

<!-- berc:generated-end -->

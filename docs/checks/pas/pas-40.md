# `PAS-40` One precision circuit mixing precision and general-grade passives

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-5, RPT-26 |

**Missing:** capacitors (C0G beside X7R).

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology. **Folds in:** [`BOM-19`](../bom/bom-19.md).

<!-- berc:facts-end -->

**Looks at.** The dividers and gain networks around a part with an accuracy, the tolerance of every order code of their resistors, the accuracy of the part they serve.

**What it catches.** The passives of one circuit that serves a part needing precision (a reference divider, a regulator's feedback divider or current-set pair, an amplifier's gain or feedback network, a matched pair, an active filter) drawn from different grades: a 0.1 % 25 ppm/K thin-film resistor beside a 1 % 100 ppm/K thick-film one in the same ratio, a C0G and an X7R in one filter, a low-leakage SET capacitor with a general-grade RSET.

**Why it matters.** The circuit is only as accurate as its weakest part: the precision parts were paid for and their accuracy is lost to the one general-grade part, which usually is an oversight (a part kept from an earlier revision, a library default, a value the precision series did not have). In a ratio, mixed technologies also bring mismatched TCRs that no longer cancel (`PAS-22`).

**Example.** An ADC reference divider of a 0.1 % thin-film top resistor and a 1 % thick-film bottom one: the ratio is good to about 1 %, ten times worse than the top part suggests.

**How to check.** For each circuit whose role carries an accuracy (`NET-23` roles around a part whose spec sets a budget, as the introduction says), compare the grades of the passives that enter that accuracy; report the general-grade ones when the circuit's budget needs the better grade (by `RPT-26`: the weak part alone exceeds `passive_share` of the part's error), naming the precision siblings. Where no part in the circuit needs precision, the mix is `PAS-41`'s; where the budget is unknown, the finding is an estimate. Tolerance alone on a single part stays `BOM-16`; one part's drift against its budget `PAS-22`.

better_erc (`erc_checks/src/pas/pas_40.rs`) takes feedback, reference and ADC input dividers and the gain networks of op-amps that an ADC reads, when the tolerance of every resistor is known. A resistor is of a higher grade when the widest tolerance in the network is more than three times its own (`grade_ratio`). The lower grade is reported when its tolerance alone, by its share in the ratio, moves the result by more than `passive_share`, a quarter by default, of the regulator's feedback voltage error. Where that error is not known, the precise resistors are taken as the sign that the circuit needs them, and the finding is an estimate; a lower grade that moves the result by no more than the precise resistors do, such as a small trim resistor in a leg, is right. Networks with a tolerance above 1 % are `BOM-16`'s; resistors of alike tolerances that do not drift alike are `PAS-22`'s. This check replaces a finding of `BOM-19` on the same resistors. Only resistors are compared: capacitors of a filter are not, `PAS-6` judges their dielectric.

The defaults of `grade_ratio` and `passive_share` are chosen values: no source states them.

**Fix.** Bring the weak part up to the grade of its siblings (same series for both parts of a ratio), or, when the circuit does not need the precision, take all of them down (`PAS-41`).

**References.** LT3045 p. 15 (RSET "should be a precision resistor"); V-BASICS; V-ARRAYAN (ratio accuracy of networks); catalogue `PAS-22`, `BOM-16`, `BOM-19`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-40"]`, or for one run with `--set PAS-40.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-40.grade_ratio` | 3 | how many times wider than the tightest a tolerance in one network is a lower grade |
| `PAS-40.tolerance_max` | 1 % | a network with a wider tolerance than this is left to BOM-16 |
| `PAS-40.passive_share` | 25 % | the share of its own error that the resistors around a part may add |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-40` reports on it.

### `pas-40_mixed_grades`

<div class="berc-sheet" markdown>
![The test schematic pas-40_mixed_grades](../../assets/schematics/pas-40_mixed_grades.svg#only-light){ width="2832" }
![The test schematic pas-40_mixed_grades](../../assets/schematics/pas-40_mixed_grades-dark.svg#only-dark){ width="2832" }
</div>

```text
  warning    PAS-40 #jwa    R10 (thick film, ±1 %) is of a lower grade than R9 (thin film, ±0.1 %) in the ADC input divider of U5: alone it moves the reading by up to 0.75 %, and the accuracy of R9 is lost (estimate) (also BOM-19)
                            part R10
                            related: part R9, part U5
                            R10 tolerance = ±1 % (sch pas-40_mixed_grades.kicad_sch)
                            R9 tolerance = ±0.1 % (sch pas-40_mixed_grades.kicad_sch)
                            accuracy needed = that of R9 (assumed precise resistors in a network show that it needs them)
                            fix: a resistor of the series of R9, or the lower grade for all of them where the circuit does not need the precision
                            input in1:e25a542731029e83
  warning    PAS-40 #6mp    R2 (thick film, ±1 %) is of a lower grade than R1 (thin film, ±0.1 %) in the feedback divider of U1: alone it moves the output voltage by up to 0.84 %, more than the 0.45 % that the ±1.8 % of the feedback voltage of U1 leaves the resistors (also BOM-19)
                            part R2
                            related: part R1, part U1
                            R2 tolerance = ±1 % (sch pas-40_mixed_grades.kicad_sch)
                            R1 tolerance = ±0.1 % (sch pas-40_mixed_grades.kicad_sch)
                            error of the feedback voltage = ±1.8 % (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            passive_share = 25 % (derived PAS-40 default)
                            fix: a resistor of the series of R1, or the lower grade for all of them where the circuit does not need the precision
                            input in1:0025fcf5bdc2ebf1
```

PAS-40 also fires on the test schematics of other checks: `bom-19_odd_one_out`.

<!-- berc:generated-end -->

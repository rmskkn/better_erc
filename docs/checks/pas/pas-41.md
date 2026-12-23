# `PAS-41` Precision passives where the circuit does not need them

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-5, RPT-26 |

**Missing:** capacitors, matched networks.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology. **Folds in:** [`BOM-19`](../bom/bom-19.md).

<!-- berc:facts-end -->

**Looks at.** The place of each precision resistor, its tolerance, the accuracy of the part it serves, where else its order code is used.

**What it catches.** Passives of a precision grade (0.1 % or tighter, low-TCR thin film or foil, matched networks, C0G or film where a class 2 dielectric meets every constraint) in a circuit whose parts do not need it: a pull-up, an LED resistor, a divider into a comparator with a 5 % threshold, a 0.1 % feedback divider on a regulator with a 3 % reference.

**Why it matters.** Precision parts cost several times more, have fewer second sources and fewer values; where the budget derived from the parts is far looser than the passive, the grade is lost cost. Often it is a leftover of a copied precision circuit or a library default.

**Example.** A buck converter with a 1.23 V reference that is good to ±4 % makes 1.8 V through a 0.1 % divider. At an output this close to the reference only a third of each resistor's error arrives at the output: 1 % parts add 0.8 % with their drift, less than a quarter of the reference's error.

**How to check.** For each circuit with a derived budget (the introduction: `passive_share` of the error of the parts it serves), compute what a general-grade part would add with `RPT-26`; report a precision part when the general grade would still fit the budget with margin, and no datasheet constraint or project figure asks for the grade. Where some passives of the circuit are precision and others not, report under this check only when the budget is loose; otherwise it is `PAS-40`. A circuit without part data is not reported (an estimate is not enough to call something waste).

better_erc (`erc_checks/src/pas/pas_41.rs`) takes the resistors whose order codes are all of ±0.1 % or tighter (`precision_tolerance`). It reports those in series with an LED or a gate and the pulls of digital pins (reset, chip select, interrupt, address and the like), where no accuracy exists. In a regulator's feedback divider and at a setting pin with a known current it computes what resistors of ±1 % and ±100 ppm/K would add over the board's temperatures (`general_tolerance`, `general_tcr`), and reports the precise ones when that stays within `passive_share` of the part's own error and the datasheet asks for no kind of resistor there. An order code that a circuit elsewhere on the board needs is left out: using it twice saves a line in the BOM. A part whose accuracy no data states is not judged. Capacitors and matched networks are not judged.

The defaults of `precision_tolerance`, `general_tolerance`, `general_tcr`, `passive_share` and `temperature_swing` are chosen values: no source states them.

**Fix.** Use the general grade, or write down why the precision is needed (a constraint in the part database, or a project figure).

**References.** V-BASICS (grades and their cost); catalogue `PAS-40`, `BOM-19`; `ANA-25`, the chain-wide counterpart, is a separate check.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-41"]`, or for one run with `--set PAS-41.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-41.precision_tolerance` | 0.1 % | a resistor of this tolerance or a tighter one is a precision part |
| `PAS-41.general_tolerance` | 1 % | the tolerance of a general-grade resistor |
| `PAS-41.general_tcr` | 100 ppm/K | the temperature coefficient of a general-grade resistor |
| `PAS-41.passive_share` | 25 % | the share of its own error that the resistors around a part may add |
| `PAS-41.temperature_swing` | 30 K | how far the board goes from 25 °C when the project states no ambient temperatures |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-41` reports on it.

### `pas-41_wasted_precision`

<div class="berc-sheet" markdown>
![The test schematic pas-41_wasted_precision](../../assets/schematics/pas-41_wasted_precision.svg#only-light){ width="2818" }
![The test schematic pas-41_wasted_precision](../../assets/schematics/pas-41_wasted_precision-dark.svg#only-dark){ width="2818" }
</div>

```text
  suggestion PAS-41 #472    R1 (thin film, ±0.1 %, ±25 ppm/K) is in series with an LED, where the exact value does not matter: a precision part costs more and has fewer second sources
                            part R1
                            R1 tolerance = ±0.1 % (datasheet Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026), p. 2)
                            fix: a general-grade part (±1 %), or a note on the sheet that says what needs the precision
                            input in1:e773b0b4637926aa
  suggestion PAS-41 #vbe    R2 (thin film, ±0.1 %, ±25 ppm/K) is on U1.3 (NRST), where the exact value does not matter: a precision part costs more and has fewer second sources
                            part R2
                            related: pin U1.3
                            R2 tolerance = ±0.1 % (datasheet Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026), p. 2)
                            fix: a general-grade part (±1 %), or a note on the sheet that says what needs the precision
                            input in1:1dfe968f36aa04d2
  suggestion PAS-41 #g75    R3 and R4 (thin film, ±0.1 %, ±25 ppm/K) are in the feedback divider of U2, whose own feedback voltage is only within ±4.1 %: general-grade resistors would add at most 0.83 %, less than the 1 % that leaves them
                            part R3, part R4
                            related: part U2, pin U2.4
                            R3 tolerance = ±0.1 % (datasheet Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026), p. 2)
                            R4 tolerance = ±0.1 % (datasheet Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026), p. 2)
                            error of the feedback voltage = ±4.1 % (datasheet SNVS124G table 7.8 p. 6)
                            passive_share = 25 % (derived PAS-41 default)
                            fix: a general-grade part (±1 %), or a note on the sheet that says what needs the precision
                            input in1:5c20556d67ed7174
```

<!-- berc:generated-end -->

# `BOM-2` Capacitor voltage, size and dielectric report: find odd ones

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5`, MPN decoding (no FEATURES id yet |

**Data it needs:** graph, part classes, values, rails, rail voltages, passive technology.

<!-- berc:facts-end -->

**Looks at.** Ceramic capacitors whose value, case, rated voltage and dielectric are known, from the parts snapshot, the order code or the fields; the voltage of their nets.

**What it catches.** A table of capacitors by value, voltage rating, case size and dielectric, with the odd ones marked: one 100 nF in 0603 among 0402s, one 16 V part where all others are 50 V, an X5R among X7Rs, a Y5V anywhere.

**Why it matters.** Odd ones are usually unintended: a library part copied from another project, or a rating chosen without the net in mind. Class II ceramics also lose capacitance with DC bias, more in small cases and at a larger fraction of their rating: a 10 µF 6.3 V X7R 0805 can lose 35-65 % at rated voltage and 12-32 % at 3.3 V, depending on the vendor. A "10 µF" on a 5 V rail in 0603 may be 3 µF in the circuit (`RATE-16`).

**Example.** A board has a single 10 nF capacitor and a single 100 kΩ resistor, which another value already on the board might replace, and input capacitors at USB that may need a 50 V rating. A person finds these by reading the BOM line by line, which this report automates.

**How to check.** Collect the fields (or decode the MPN), group by value and case, and report the capacitors in another rating or dielectric that the most common kind of the group could replace on their nets.

better_erc (`erc_checks/src/bom/bom_2.rs`) takes the capacitors of one value and case. Where more than half of them, and three at least (`usual_min`, a chosen value), share one rated voltage and dielectric, that is the usual kind. It reports the others, in one finding for the value and case, when the usual kind would do in their place: it stands the working voltage with the derating of the project (`ceramic_capacitor_v`), and its dielectric covers at least the same temperatures with no more change. A capacitor on a net of unknown voltage is not judged, so one with a reason for its rating is not reported. The case size is judged by `BOM-3` and `BOM-11`, and a single capacitor of another dielectric among its like on one sheet by `BOM-19`.

**Fix.** Harmonise ratings and sizes where nothing speaks against it; size voltage and case for the DC-bias derating the circuit needs.

**References.** EPCI DC bias §2 (technical background), §3 (impact on designs); catalogue `RATE-1`, `RATE-16`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-2"]`, or for one run with `--set BOM-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-2.usual_min` | 3 | the fewest capacitors of one rating and dielectric, and more than half of those of the value and case, that make it the usual one |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-2` reports on it.

### `bom-2_second_ratings`

<div class="berc-sheet" markdown>
![The test schematic bom-2_second_ratings](../../assets/schematics/bom-2_second_ratings.svg#only-light){ width="2261" }
![The test schematic bom-2_second_ratings](../../assets/schematics/bom-2_second_ratings-dark.svg#only-dark){ width="2261" }
</div>

```text
  suggestion BOM-2 #q23     C5 (50 V X7R) and C6 (16 V X5R) are 100 nF in 0402 like 6 others of 16 V X7R (C1, C2, C3, C4, C18 and C19), which would do on their nets: one more line in the BOM for nothing
                            part C5, part C6
                            related: net +3V3, net GND, part C1, part C2, part C3, part C4, part C18, part C19
                            C5 rated voltage = 50 V (sch bom-2_second_ratings.kicad_sch)
                            C5 dielectric = X7R (sch bom-2_second_ratings.kicad_sch)
                            C6 rated voltage = 16 V (sch bom-2_second_ratings.kicad_sch)
                            C6 dielectric = X5R (sch bom-2_second_ratings.kicad_sch)
                            C1 rated voltage = 16 V (sch bom-2_second_ratings.kicad_sch)
                            C1 dielectric = X7R (sch bom-2_second_ratings.kicad_sch)
                            C5 working voltage = +3V3 (3.3 V) to GND (0 V) (derived voltage from the net name)
                            C6 working voltage = +3V3 (3.3 V) to GND (0 V) (derived voltage from the net name)
                            fix: the usual capacitor in their place, or a note why this one is different
                            input in1:1a9bb18b39b5580b
```

<!-- berc:generated-end -->

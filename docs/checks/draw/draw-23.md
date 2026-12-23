# `DRAW-23` Value or a field says DNP, NF or DNF while the part's DNP attribute is not set: the sheet, the BOM and the placement files disagree ≈ BOM-13

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-20 |

**Data it needs:** graph, fitted parts. **Folds in:** [`BOM-13`](../bom/bom-13.md).

<!-- berc:facts-end -->

**Looks at.** Symbol fields and attributes.

**What it catches.** A fitted part whose value or another field says DNP, DNF, NF or DNM: its DNP attribute (in the variant view, `NET-20`) is not set.

**Why it matters.** The text marks nothing: the part stays in the BOM and placement files and is bought and placed with a value of "DNP"; the sheet does not cross it out.

**How to check.** Three forms count, upper or lower case:

- The whole text of any field is `DNP`, `DNF` or `DNM`, or `NF` in capitals.
- The Value has `DNP`, `DNF` or `DNM` as a word of its own, with a space or any sign around it: `10k DNP`, `10k-DNP`, `100n (DNF)`. The text variable `${DNP}` shows the attribute itself and does not count. `NF` counts only alone, because `100 NF` is a capacitance.
- A field named `DNP`, `DNF` or `DNM` says `yes`, `true`, `y`, `x` or `1`.

A remark in another field ("DNP on rev B") is not a finding.

**Fix.** Set the DNP attribute and keep the real value in the Value field.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-23` reports on it.

### `draw-23_dnp_text`

<div class="berc-sheet" markdown>
![The test schematic draw-23_dnp_text](../../assets/schematics/draw-23_dnp_text.svg#only-light){ width="1715" }
![The test schematic draw-23_dnp_text](../../assets/schematics/draw-23_dnp_text-dark.svg#only-dark){ width="1715" }
</div>

```text
  warning    DRAW-23 #5r6   R2: Value says `DNP`, but the DNP attribute is not set
                            part R2
                            R2.Value = DNP (sch draw-23_dnp_text.kicad_sch)
                            fix: set the DNP attribute and keep the part's real value, or remove the text if it is fitted
  warning    DRAW-23 #c53   R3: Value says `10k DNP`, but the DNP attribute is not set
                            part R3
                            R3.Value = 10k DNP (sch draw-23_dnp_text.kicad_sch)
                            fix: set the DNP attribute and keep the part's real value, or remove the text if it is fitted
  warning    DRAW-23 #82r   R5: Config says `DNF`, but the DNP attribute is not set
                            part R5
                            R5.Config = DNF (sch draw-23_dnp_text.kicad_sch)
                            fix: set the DNP attribute and keep the part's real value, or remove the text if it is fitted
  warning    DRAW-23 #8rd   R6: Value says `NF`, but the DNP attribute is not set
                            part R6
                            R6.Value = NF (sch draw-23_dnp_text.kicad_sch)
                            fix: set the DNP attribute and keep the part's real value, or remove the text if it is fitted
  warning    DRAW-23 #hq8   R8: DNP says `yes`, but the DNP attribute is not set
                            part R8
                            R8.DNP = yes (sch draw-23_dnp_text.kicad_sch)
                            fix: set the DNP attribute and keep the part's real value, or remove the text if it is fitted
```

<!-- berc:generated-end -->

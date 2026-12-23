# `BOM-13` Variant: a part's DNP flag disagrees with its per-variant fields

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `IMP-1` (variant data from the schematic), `IMP-8` |

**Missing:** the BOM and placement files are not compared.

**Data it needs:** graph, fitted parts.

<!-- berc:facts-end -->

**Looks at.** The DNP flag of each part in the base design and in each design variant, and the value, MPN and footprint that a variant sets (KiCad 10 design variants).

**What it catches.** A part whose DNP flag in the base design is the opposite of its flag in every variant, so that a BOM or placement file made without a variant has a part that no variant has, or lacks one that all have. A variant that leaves a part out and still gives it a value, MPN or footprint of its own. A variant that fits a part and empties its value or MPN.

**Why it matters.** Variants live as overrides on top of the base design. Tools that read only the base flag (a plain netlist, an older BOM export, an importer) see neither variant correctly: they list parts that no variant fits, or miss parts every variant fits. The assembler builds what the file says.

**Example.** A board has two variants, and two 0 Ω links are DNP in both, but a BOM export that ignores the variant shows them placed. Its USB hub carries alternate MPNs that mix the 2-port USB2512B and the 4-port USB2514B in one line, so a variant BOM could get the wrong hub: it needs per-variant MPNs and per-variant BOM exports.

**How to check.** Read the variant overrides from the schematic, whichever variant is checked. The comparison with the base design needs at least two variants: with one, the difference is what the variant is for. A field that a variant states again with the text of the base design is not reported, and neither is a value that itself says `DNP`. BOM and placement files are not read.

**Fix.** Keep variant data in the variant mechanism, not in base flags and comments; export BOM and placement per variant.

**References.** KiCad variants ("Understanding design variants", "Generating variant-aware outputs").

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-13` reports on it.

### `bom-13_variant_flags`

<div class="berc-sheet" markdown>
![The test schematic bom-13_variant_flags](../../assets/schematics/bom-13_variant_flags.svg#only-light){ width="938" }
![The test schematic bom-13_variant_flags](../../assets/schematics/bom-13_variant_flags-dark.svg#only-dark){ width="938" }
</div>

```text
  warning    BOM-13 #hcj    R1 and R2: fitted in the base design but in none of the variants Full and Lite, so a BOM or placement file made without a variant places what no variant has
                            part R1, part R2
                            R1 base DNP = no (sch bom-13_variant_flags.kicad_sch)
                            R2 base DNP = no (sch bom-13_variant_flags.kicad_sch)
                            fix: set the DNP attribute in the base design too, or export the BOM and the placement file for each variant
  warning    BOM-13 #vr8    R3: not fitted in the base design but in each of the variants Full and Lite, so a BOM or placement file made without a variant leaves out what every variant has
                            part R3
                            R3 base DNP = yes (sch bom-13_variant_flags.kicad_sch)
                            fix: clear the DNP attribute in the base design, or export the BOM and the placement file for each variant
  warning    BOM-13 #v5m    R4: not fitted in the variant Lite, which still gives it fields of its own: R4 Value 22k
                            part R4
                            R4 base DNP = no (sch bom-13_variant_flags.kicad_sch)
                            R4 variant Value = 22k (sch bom-13_variant_flags.kicad_sch)
                            fix: clear the variant's DNP attribute if it fits the part, else remove the variant's fields
                            input in1:8335e67ad31658c7
  warning    BOM-13 #bw5    R5: fitted in the variant Lite, which empties what the base design states: R5 MPN
                            part R5
                            R5 base DNP = no (sch bom-13_variant_flags.kicad_sch)
                            R5 variant MPN =  (sch bom-13_variant_flags.kicad_sch)
                            fix: fill the variant's field in, or set the variant's DNP attribute
                            input in1:9c7bea735fc95c1b
```

<!-- berc:generated-end -->

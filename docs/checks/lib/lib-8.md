# `LIB-8` Pads too small or too large for the terminals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-5 |

**Missing:** every part without a chip case size.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** The two copper pads of each placed chip resistor, thermistor, capacitor, inductor, ferrite bead, diode, LED, and fuse in the board file. Its case size comes from the footprint name (`0402`, `1005Metric`), otherwise from the case of its MPN in the parts snapshot.

**What it catches.** A chip footprint whose pads do not fit the body of its case size: pads that end under the body or hardly reach past it, pads that reach much too far out, pads so far apart that the ends of the body do not rest on them, pads that are much narrower or wider than the body, or two pads of unequal area.

**Why it matters.** The footprint is drawn once and reused for years, so a marginal pattern costs yield on every batch. Pads that are too small wet poorly and crack in thermal cycling. On a small part, pads that are too large or unequal cause tombstoning: one end wets first and pulls the part upright. This is found at assembly, and often only as a few percent of bad joints.

**Example.** A resistor in a 0603 case (1.6 × 0.8 mm) is placed on pads whose outer ends are 1.66 mm apart. Only 0.03 mm of each pad is left past the body, so no solder fillet can form at its ends.

**How to check.** better_erc (`erc_checks/src/lib/lib_8.rs`) takes the nominal body length and width from the metric name of the case size, and measures the pads in the footprint's own frame, along and across the line between them. A pad must reach at least `toe_min` (0.1 mm) and at most `toe_max` (1 mm) past the body, and at least `under_min` (10 % of the body length) under it. Its width must lie between `width_min` and `width_max` (0.8 and 1.7 times the body width), and the smaller pad may lack at most `uneven_max` (10 %) of the area of the larger. The limits are chosen values, not from a standard: they leave room for the reflow and hand-solder patterns of the KiCad library. There is one finding per library footprint. A footprint without exactly two plain surface-mount pads on one axis is not judged, nor is a part whose case size is unknown.

For other packages, compare the pads by hand with the land pattern in the datasheet: the part data holds no terminal dimensions. Test case `lib-8_chip_pads`.

**Fix.** Use the vendor's recommended land pattern, or one generated per IPC-7351B from the package drawing, as KiCad's footprint generators do. Check with the assembler for their stencil and process.

**References.** IPC-7351B; SLUA271 §3.2 (land pad design), §3.3 (lead finger pad PCB design); KLC F4.1, F6.3 (pad requirements for SMD footprints).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-8"]`, or for one run with `--set LIB-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-8.toe_min` | 0.1 mm | least a pad reaches past the end of a chip's body, for the solder at its end |
| `LIB-8.toe_max` | 1 mm | most a pad reaches past the end of a chip's body |
| `LIB-8.under_min` | 0.1 | least a pad reaches under a chip's body, as a share of the body's length |
| `LIB-8.width_min` | 0.8 | least width of a pad, as a share of the body's width |
| `LIB-8.width_max` | 1.7 | most width of a pad, as a share of the body's width |
| `LIB-8.uneven_max` | 0.1 | most the smaller pad of a chip may lack of the larger one's area, as a share of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-8` reports on it.

### `lib-8_chip_pads`

<div class="berc-sheet" markdown>
![The test schematic lib-8_chip_pads](../../assets/schematics/lib-8_chip_pads.svg#only-light){ width="1366" }
![The test schematic lib-8_chip_pads](../../assets/schematics/lib-8_chip_pads-dark.svg#only-dark){ width="1366" }
</div>

```text
  warning    LIB-8 #j1x     Fixture:C_0402_WidePads (C1): for case 0402, a body of 1.0 × 0.5 mm, a pad is 1.00 mm wide
                            part C1
                            pads = for case 0402, a body of 1.0 × 0.5 mm, a pad is 1.00 mm wide (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:7078d2543c76c548
  warning    LIB-8 #e6y     Fixture:C_0402_UnevenPads (C2): for case 0402, a body of 1.0 × 0.5 mm, one pad has 81 % of the other's area, so the solder pulls unevenly
                            part C2
                            pads = for case 0402, a body of 1.0 × 0.5 mm, one pad has 81 % of the other's area, so the solder pulls unevenly (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:b0a1628423f16517
  warning    LIB-8 #9cs     Fixture:D_0805_PadsApart (D1): for case 0805, a body of 2.0 × 1.2 mm, the 2.10 mm between the pads leave none of the body on them
                            part D1
                            pads = for case 0805, a body of 2.0 × 1.2 mm, the 2.10 mm between the pads leave none of the body on them (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:8ae6b76b52513bca
  warning    LIB-8 #0hn     Fixture:R_0603_ShortToe (R1): for case 0603, a body of 1.6 × 0.8 mm, the pads reach only 0.03 mm past each end of the body
                            part R1
                            pads = for case 0603, a body of 1.6 × 0.8 mm, the pads reach only 0.03 mm past each end of the body (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:b64d867c1dac589b
  warning    LIB-8 #mk5     Fixture:R_1206_PadsUnderBody (R2): for case 1206, a body of 3.2 × 1.6 mm, the pads end 0.10 mm inside each end of the body
                            part R2
                            pads = for case 1206, a body of 3.2 × 1.6 mm, the pads end 0.10 mm inside each end of the body (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:ec79e140ac7dccd8
  warning    LIB-8 #0hs     Fixture:R_ShortToe (R7): for case 0603, a body of 1.6 × 0.8 mm, the pads reach only 0.03 mm past each end of the body
                            part R7
                            pads = for case 0603, a body of 1.6 × 0.8 mm, the pads reach only 0.03 mm past each end of the body (pcb lib-8_chip_pads.kicad_pcb)
                            fix: take the land pattern the part's datasheet recommends, or the footprint of the KiCad library for this case size; then update the board from the library
                            input in1:9d2591c8ea3ebc0c
```

LIB-8 also fires on the test schematics of other checks: `lay-14_barrier_distance`.

<!-- berc:generated-end -->

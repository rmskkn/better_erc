# `LIB-5` Pins missing or duplicated against the package

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on netlist, CFG-5 |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** The pin numbers of each IC's symbol, unplaced units included, and the pin count in its footprint's name.

**What it catches.** A symbol whose pin numbers do not cover the package: pins of a QFN-32 numbered 1-31, an exposed pad missing, a number used twice for two different functions, or numbers beyond the package's count.

**Why it matters.** A missing pin has no net: a ground or supply pin left out of the symbol stays unconnected on the board, and nothing reports it because the schematic has no pin to leave unconnected. A duplicated number joins two functions on one pad. Both usually come from a symbol drawn from the wrong package variant of the part (the TSSOP pinout on a QFN footprint).

**Example.** A TPS62130 (VQFN-16 with exposed pad) drawn with pins 1-16 and no pin 17 for the pad, which the datasheet requires on ground: the pad is unconnected on the board (`LIB-10`). Or a symbol with two pins numbered 7, one `VDD` and one `NC`.

**How to check.** The count comes from the footprint's name as KiCad's libraries write it (`QFN-24-1EP_4x4mm`, `SOIC-8`, `SOT-23-5`); a name read in no such way gives no count. Findings, one per part: a number from 1 to the count that no pin has; no pin for the exposed pad of a `-1EP` package; numbers beyond the count, where one more is accepted as a pad the name leaves out; one number with two different names. Skipped numbers in packages with removed pins (KLC F2.4, `MSOP-12-16`) are not findings, nor are symbols numbered in another way (`A1`). With the footprint on the board, `LIB-16` compares the numbers with its pads instead. One number drawn on two nets is `LIB-13`, or `LIB-16`.

**Fix.** Redraw the symbol from the datasheet's pin table for the package actually used; number the exposed pad one above the pin count (KLC S3.7).

**References.** KLC S3.7 (pin numbering for exposed pads), S4.5 (omitted pins), F2.4 (footprints with removed pins); KiCad ERC "Duplicate pins with different nets".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-5` reports on it.

### `lib-5_pin_counts`

<div class="berc-sheet" markdown>
![The test schematic lib-5_pin_counts](../../assets/schematics/lib-5_pin_counts.svg#only-light){ width="2799" }
![The test schematic lib-5_pin_counts](../../assets/schematics/lib-5_pin_counts-dark.svg#only-dark){ width="2799" }
</div>

```text
  warning    LIB-5 #1qs     U1: the symbol has no pin for the exposed pad
                            part U1
                            footprint = Package_DFN_QFN:QFN-16-1EP_3x3mm_P0.5mm_EP1.75x1.75mm (sch lib-5_pin_counts.kicad_sch)
                            fix: draw the symbol from the datasheet's pin table for this package; number an exposed pad one above the last lead
  warning    LIB-5 #1ac     U2: the symbol has no pin 8
                            part U2
                            footprint = Package_SO:SOIC-8_3.9x4.9mm_P1.27mm (sch lib-5_pin_counts.kicad_sch)
                            fix: draw the symbol from the datasheet's pin table for this package; number an exposed pad one above the last lead
  warning    LIB-5 #zrq     U3: the package has no pins 6, 7 and 8
                            part U3, pin U3.6, pin U3.7, pin U3.8
                            footprint = Package_TO_SOT_SMD:SOT-23-5 (sch lib-5_pin_counts.kicad_sch)
                            fix: draw the symbol from the datasheet's pin table for this package; number an exposed pad one above the last lead
  warning    LIB-5 #wqw     U4: the symbol uses number 7 for P7 and VDD
                            part U4, pin U4.7
                            footprint = Package_SO:SOIC-8_3.9x4.9mm_P1.27mm (sch lib-5_pin_counts.kicad_sch)
                            fix: draw the symbol from the datasheet's pin table for this package; number an exposed pad one above the last lead
```

LIB-5 also fires on the test schematics of other checks: `ana-19_dac_load`, `ana-2_clock_beside_analog`, `bom-23_order_codes_differ`, `bom-4_placement`, `bom-4_resistor_arrays`, `dbg-23_spare_gpios`, `i2c-11_sensors_on_second_sheet`.

<!-- berc:generated-end -->

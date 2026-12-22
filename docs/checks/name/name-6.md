# `NAME-6` Suggest per page designators; highlight missing ones

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (sheet path per component |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** Designators and the sheet each part is on.

**What it catches.** A multi-sheet design numbered across the whole project instead of per sheet (R1xx on sheet 1, R2xx on sheet 2, ...), and, where per-sheet numbering is used, parts whose number does not match their sheet.

**Why it matters.** Per-sheet numbers tell anyone holding the board or the BOM where in the schematic a part lives: R607 is on sheet 6. Revisions also stay stable: adding a part on sheet 3 does not shift the numbers on sheet 5. Our boards number this way (B200A's MCU sheet holds U1801-U1803, R1802 and R1807).

**Example.** A part moved from sheet 2 to sheet 7 keeps R214; a reviewer looks for it on sheet 2.

**How to check.** Compare each designator's hundreds (or thousands) with its sheet number; report mismatches, and suggest the scheme when the project uses flat numbering.

**Fix.** KiCad's annotation can start numbering at the sheet number × 100 or × 1000.

**References.** KiCad Eeschema "Annotation tool" (numbering from the sheet number × 100 or × 1000).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-6` reports on it.

### `name-6_per_sheet_designators`

<div class="berc-sheet" markdown>
![The test schematic name-6_per_sheet_designators](../../assets/schematics/name-6_per_sheet_designators.svg#only-light){ width="1009" }
![The test schematic name-6_per_sheet_designators](../../assets/schematics/name-6_per_sheet_designators-dark.svg#only-dark){ width="1009" }
</div>

```text
  suggestion NAME-6 #2bc    R214 is on page 3 (/Power/), outside its series 3xx
                            sheet /Power/, part R214
                            fix: re-annotate the part with its sheet's series, or move it back
```

NAME-6 also fires on the test schematics of other checks: `draw-13_sheet_pin_sides`, `draw-16_fill_and_frame`, `draw-17_off_centre`, `draw-57_repeated_circuit`, `wire-1_bus_member_named_deeper`, `wire-1_bus_member_named_on_root`, `wire-4_sheet_pins`, `wire-6_global_on_one_sheet`.

<!-- berc:generated-end -->

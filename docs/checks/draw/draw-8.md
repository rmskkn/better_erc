# `DRAW-8` Reference or value reading vertically: the fields of a rotated part turned with it instead of being placed horizontally

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the shown Reference and Value of each symbol, and which way they read.

Vertical text is read with a tilted head. The field angle in the file is relative to the symbol: the effective angle is field angle plus symbol rotation, so horizontal text on a part rotated by 90° has a field angle of 90°.

**Scope.** One finding per symbol, on a turned part or an upright one. Hidden fields, other fields (a tolerance, an MPN) and the names of power symbols are not checked.

**Fix.** Select the part and press `O` (Autoplace Fields), or turn the field with `R`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-8` reports on it.

### `draw-8_vertical_fields`

<div class="berc-sheet" markdown>
![The test schematic draw-8_vertical_fields](../../assets/schematics/draw-8_vertical_fields.svg#only-light){ width="815" }
![The test schematic draw-8_vertical_fields](../../assets/schematics/draw-8_vertical_fields-dark.svg#only-dark){ width="815" }
</div>

```text
  suggestion DRAW-8 #w2j    R2: Reference and Value read vertically
                            sheet /, item R2 Reference, item R2 Value
                            fix: place the text horizontally: select the part and autoplace its fields (`O`)
  suggestion DRAW-8 #1rr    R4: Value reads vertically
                            sheet /, item R4 Value
                            fix: place the text horizontally: select the part and autoplace its fields (`O`)
```

DRAW-8 also fires on the test schematics of other checks: `draw-11_vertical_label`, `draw-34_label_side_gap`, `draw-40_carried_cluster`, `draw-41_test_points`, `draw-59_bus_breakout_labels`.

<!-- berc:generated-end -->

# `DRAW-13` Hierarchical sheet symbol with input pins on its right side or output pins on its left

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-21, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

On the parent sheet the sheet symbols are the block diagram; inputs left, outputs right make it read as signal flow.

Found from the shape and the edge of each sheet pin: an `input` pin on the right edge or an `output` pin on the left edge is a finding, one per sheet symbol, naming every such pin.

**Scope.** Bidirectional, tri-state and passive pins have no flow and may sit on either side. Pins on the top or bottom edge, where power belongs, are not checked.

The fix: move the input pins to the left edge and the output pins to the right.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-13` reports on it.

### `draw-13_sheet_pin_sides`

<div class="berc-sheet" markdown>
![The test schematic draw-13_sheet_pin_sides](../../assets/schematics/draw-13_sheet_pin_sides.svg#only-light){ width="1839" }
![The test schematic draw-13_sheet_pin_sides](../../assets/schematics/draw-13_sheet_pin_sides-dark.svg#only-dark){ width="1839" }
</div>

```text
  suggestion DRAW-13 #q7j   sheet Backwards at x 127 y 50.8 has input IN on its right and output OUT on its left
                            sheet /, item sheet Backwards
                            fix: move input pins to the left edge and output pins to the right
  suggestion DRAW-13 #0pa   sheet Output left at x 203.2 y 50.8 has output OUT on its left
                            sheet /, item sheet Output left
                            fix: move input pins to the left edge and output pins to the right
```

<!-- berc:generated-end -->

# `DRAW-12` Symbol placed so its inputs face right and its outputs left (pin types as drawn, after rotation and mirror), against the sheet's left-to-right flow

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| info | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A hint, never a warning. Library orientation is the default. Mirroring, or even an upside-down IC, is fine when it makes the signal flow read better, such as a level shifter whose line side faces the connector it serves.

Found from each shown pin's side after the placement transform and its electrical type. A symbol fires when more inputs leave its body to the right than to the left and more outputs to the left than to the right. Inputs are `input` pins; outputs are `output`, `tri_state`, `open_collector` and `open_emitter` pins. Power pins do not count: a chip's supply and ground pins sit on either side. A symbol with a supply output on its left or right, such as a regulator or a load switch, is judged by its power path instead: supply inputs (`power_in`) against supply outputs (`power_out`). Its enable and limit inputs often sit beside the output and do not count. A symbol in its library orientation, neither mirrored nor turned, is the library's choice and is not reported.

The fix: mirror the symbol back, or turn it the other way, so inputs face left and outputs right.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-12` reports on it.

### `draw-12_right_to_left`

<div class="berc-sheet" markdown>
![The test schematic draw-12_right_to_left](../../assets/schematics/draw-12_right_to_left.svg#only-light){ width="1690" }
![The test schematic draw-12_right_to_left](../../assets/schematics/draw-12_right_to_left-dark.svg#only-dark){ width="1690" }
</div>

```text
  info       DRAW-12 #qwh   U2 body at x 106.68 y 63.5 reads right to left: inputs +, - on its right, outputs pin 1 on its left (mirrored (y))
                            sheet /, item U2 body
                            fix: mirror or turn it back so inputs face left and outputs right; keep it only where the sheet reads better this way
  info       DRAW-12 #e6n   U3 body at x 162.56 y 63.5 reads right to left: inputs +, - on its right, outputs pin 1 on its left (turned 180°)
                            sheet /, item U3 body
                            fix: mirror or turn it back so inputs face left and outputs right; keep it only where the sheet reads better this way
```

<!-- berc:generated-end -->

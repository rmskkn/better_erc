# `DRAW-1` Ground symbol not pointing down (rotated or mirrored)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-21, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A ground symbol on its side reads as a signal; with ground down, the vertical axis reads as voltage.

Found from where the symbol's graphics lie from its pin, after rotation and mirror: a ground symbol whose graphics lie above, left or right of the pin is a finding. A symbol turned and mirrored back to pointing down is fine, and so is one mirrored left to right.

**Scope.** Power symbols whose name reads as a ground: `GND`, `AGND`, `PGND`, `VSS`, `EARTH`, `CHASSIS`. A symbol without graphics, with more than one pin, or drawn evenly around its pin shows no direction and is not checked. Labels are not checked.

The fix: place the symbol below the pin or wire it grounds, pointing down.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-1` reports on it.

### `draw-1_ground_direction`

<div class="berc-sheet" markdown>
![The test schematic draw-1_ground_direction](../../assets/schematics/draw-1_ground_direction.svg#only-light){ width="1754" }
![The test schematic draw-1_ground_direction](../../assets/schematics/draw-1_ground_direction-dark.svg#only-dark){ width="1754" }
</div>

```text
  suggestion DRAW-1 #y4e    power AGND at x 83.82 y 60.96 points right, a ground points down
                            sheet /, item power AGND
                            fix: place it below the pin or wire it grounds, pointing down
  suggestion DRAW-1 #fdf    power DGND at x 165.1 y 60.96 points up, a ground points down
                            sheet /, item power DGND
                            fix: place it below the pin or wire it grounds, pointing down
  suggestion DRAW-1 #fan    power PGND at x 127 y 60.96 points up, a ground points down
                            sheet /, item power PGND
                            fix: place it below the pin or wire it grounds, pointing down
```

DRAW-1 also fires on the test schematics of other checks: `draw-12_right_to_left`, `draw-8_vertical_fields`.

<!-- berc:generated-end -->

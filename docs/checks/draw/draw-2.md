# `DRAW-2` Positive supply symbol not pointing up (negative rails pointing down are right)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A supply hanging below a part reads as a ground.

Found from where the symbol's graphics lie from its pin, after rotation and mirror: a positive supply symbol whose graphics lie below, left or right of the pin is a finding.

**Scope.** Power symbols whose name reads as a rail (`+3V3`, `+5V_USB`, `VCC`, `VBUS`). A name with a negative voltage or marker (`-5V`, `5V_NEG`, `VEE`) is a negative rail: it may point down, and this check leaves it alone either way. A `PWR_FLAG` names no supply and may point anywhere. A symbol without graphics, with more than one pin, or drawn evenly around its pin shows no direction and is not checked.

The fix: place the symbol above the pin or wire it feeds, pointing up.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-2` reports on it.

### `draw-2_supply_direction`

<div class="berc-sheet" markdown>
![The test schematic draw-2_supply_direction](../../assets/schematics/draw-2_supply_direction.svg#only-light){ width="1498" }
![The test schematic draw-2_supply_direction](../../assets/schematics/draw-2_supply_direction-dark.svg#only-dark){ width="1498" }
</div>

```text
  suggestion DRAW-2 #rvq    power +12V at x 127 y 40.64 points down, a positive supply points up
                            sheet /, item power +12V
                            fix: place it above the pin or wire it feeds, pointing up
  suggestion DRAW-2 #9vw    power +1V8 at x 165.1 y 40.64 points down, a positive supply points up
                            sheet /, item power +1V8
                            fix: place it above the pin or wire it feeds, pointing up
  suggestion DRAW-2 #7dx    power +5V at x 83.82 y 40.64 points right, a positive supply points up
                            sheet /, item power +5V
                            fix: place it above the pin or wire it feeds, pointing up
```

DRAW-2 also fires on the test schematics of other checks: `draw-12_right_to_left`.

<!-- berc:generated-end -->

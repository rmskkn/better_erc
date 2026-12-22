# `DRAW-5` Diagonal wire segment

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the two ends of each wire segment.

**What it catches.** A wire segment that is neither horizontal nor vertical, by however little.

**Why it matters.** Diagonal wires cross more and are harder to follow. A slightly slanted one is usually left over after a drag: one of its ends has moved off the row or column it was drawn on.

**Scope.** Bus entries are diagonal by design and not reported; buses are left out.

**Fix.** Draw it again as horizontal and vertical segments.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-5` reports on it.

### `draw-5_diagonal_wire`

<div class="berc-sheet" markdown>
![The test schematic draw-5_diagonal_wire](../../assets/schematics/draw-5_diagonal_wire.svg#only-light){ width="586" }
![The test schematic draw-5_diagonal_wire](../../assets/schematics/draw-5_diagonal_wire-dark.svg#only-dark){ width="586" }
</div>

```text
  suggestion DRAW-5 #1aj    wire of R1.2 runs diagonally from x 50.8 y 45.72 to x 58.42 y 53.34
                            sheet /, item wire of R1.2
                            fix: draw it as horizontal and vertical segments
```

<!-- berc:generated-end -->

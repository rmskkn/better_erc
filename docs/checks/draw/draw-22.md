# `DRAW-22` Reference designator hidden on a placed part (power symbols, logos and mounting holes aside)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry, part classes.

<!-- berc:facts-end -->

**Looks at.** Symbol fields: whether each placed symbol shows its Reference.

A part without a visible reference cannot be named in review, the BOM or on the board.

**Scope.** One finding per part; a part with several units is reported when any of them hides it, and the message names the units. Left out are power symbols, symbols without pins (logos, document links, plain fiducials), mounting holes, parts left off the board and parts not annotated yet.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-22` reports on it.

### `draw-22_hidden_reference`

<div class="berc-sheet" markdown>
![The test schematic draw-22_hidden_reference](../../assets/schematics/draw-22_hidden_reference.svg#only-light){ width="917" }
![The test schematic draw-22_hidden_reference](../../assets/schematics/draw-22_hidden_reference-dark.svg#only-dark){ width="917" }
</div>

```text
  suggestion DRAW-22 #22e   R2: the reference designator is hidden
                            part R2
                            fix: show the symbol's Reference field
```

<!-- berc:generated-end -->

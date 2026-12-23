# `DRAW-15` Decoupling capacitor drawn far from the power pin it serves, or on another sheet ≈ LAY-17

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-22, NET-26 |

**Data it needs:** drawing geometry, part classes, rails, values. **Folds in:** [`LAY-17`](../lay/lay-17.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), part classes, capacitor values, the power rails and their supply pins.

**What it catches.** Decoupling capacitors parked away from the parts they serve: a row on a rail symbol of its own, far from every part on that rail or on a sheet without one.

**Why it matters.** The layout is placed from the schematic. Capacitors drawn in a pile end up in a pile, and nobody can tell which pin was short of one.

**How to check.** A row is one or more capacitors wired to each other and to a supply symbol or a label, and to no other part. A capacitor wired to a supply pin is not judged at any distance: the wire says what it serves. A row counts when at least one of its capacitors is from the rail to ground and at most `max_decoupling`; larger ones store charge for the whole rail.

- On a sheet with a supply pin of the rail, the row is a finding when the gap to the nearest part on the rail is above `distance_max`. Resistors, LEDs, jumpers and test points are not parts to decouple. A row of eight capacitors beside a large MCU stays below the limit.
- On a sheet where no part is on the rail, the row is a finding when another sheet draws supply pins of it, for example when the parts are inside a sub-sheet and their capacitors were left in the parent.

The rows of one rail on one sheet are one finding. A row on a hierarchical label or a sheet pin is not judged.

The defaults of `distance_max` (50 mm) and `max_decoupling` (1 µF) are chosen values, not taken from a standard.

**Fix.** Draw each capacitor beside the supply pin it serves, wired to it, in the order of the pins.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-15"]`, or for one run with `--set DRAW-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-15.distance_max` | 50 mm | farthest a row of capacitors on a rail may stand from the nearest part it could serve, gap between the symbols |
| `DRAW-15.max_decoupling` | 0.000001 F | the largest capacitor counted as local decoupling |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-15` reports on it.

### `draw-15_distant_decoupling`

<div class="berc-sheet" markdown>
![The test schematic draw-15_distant_decoupling](../../assets/schematics/draw-15_distant_decoupling.svg#only-light){ width="1930" }
![The test schematic draw-15_distant_decoupling](../../assets/schematics/draw-15_distant_decoupling-dark.svg#only-dark){ width="1930" }
</div>

```text
  suggestion DRAW-15 #nk5   no part on this sheet is supplied from +1V8, the rail of C6 and C7: its supply pins are on /Load/
                            sheet /, net +1V8, part C6, part C7
                            related: sheet /Load/
                            fix: draw each capacitor beside the supply pin it serves, on that part's sheet
  suggestion DRAW-15 #kma   C1 and C2 on +3V3 stand 94.49 mm from the nearest pin to serve (U1.1), more than 50, and no wire says which one is meant
                            sheet /, net +3V3, part C1, part C2
                            related: pin U1.1
                            fix: draw each capacitor beside the supply pin it serves, wired to it
                            input in1:0460f45cff67e535
```

<!-- berc:generated-end -->

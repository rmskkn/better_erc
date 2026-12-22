# `DRAW-53` Sheet joined by labels more than by wires

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry, part classes.

<!-- berc:facts-end -->

**Looks at.** Part classes, the schematic drawing (geometry).

**What it catches.** A sheet on which most of the pins that reach another part do so through a label rather than a wire.

**Why it matters.** Labels are the right tool between sections and sheets. Inside a function they cut the circuit into pieces that a reader joins by searching for names, and a sheet drawn that way reads as a list of parts rather than a circuit.

**How to check.** On each sheet, every drawn pin of a part is counted once: wired when a wire (or a pin on pin) joins it to a pin of another part, labelled when it reaches no other part's pin but carries a local or global label. Pins on power or ground symbols alone, on hierarchical labels alone (the sheet's ports), open pins and the pins of connectors and test points count neither way. The sheet is reported when the labelled share of the counted pins is above `share_max` (0.4 by default). A sheet with fewer than `pins_min` counted pins (20) is not judged.

**Fix.** Wire the parts of each function to each other. Keep labels for links between sections and sheets.

**References.** Catalogue `DRAW-52`, `DRAW-54`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-53"]`, or for one run with `--set DRAW-53.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-53.share_max` | 0.4 | largest share of a sheet's joined pins that may reach their net by a label rather than a wire |
| `DRAW-53.pins_min` | 20 | fewest joined pins a sheet needs before its share is judged |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-53` reports on it.

### `draw-53_label_share`

<div class="berc-sheet" markdown>
![The test schematic draw-53_label_share](../../assets/schematics/draw-53_label_share.svg#only-light){ width="985" }
![The test schematic draw-53_label_share](../../assets/schematics/draw-53_label_share-dark.svg#only-dark){ width="985" }
</div>

```text
  warning    DRAW-53 #pmk   24 of 24 joined pins (100%) reach their net by a label, not a wire: more than 40%
                            sheet /
                            fix: wire the parts of each function to each other; keep labels for links between sections and sheets
```

DRAW-53 also fires on the test schematics of other checks: `draw-10_label_column`, `draw-57_cells_in_a_row`.

<!-- berc:generated-end -->

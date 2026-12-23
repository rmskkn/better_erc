# `DRAW-10` Labels stacked next to each other but not aligned (anchors a grid step or two apart)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-21, NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the anchors of local, global and hierarchical labels and the wires through them.

**What it catches.** A horizontal label that slipped a grid step or two off a column of three or more labels of the same justification.

**Why it matters.** A column of labels reads like a pin list; a step off looks careless.

**How to check.** Labels are clustered into columns first: the same kind and justification, each within `row_gap` (7.62 mm) in y of the next one, and all anchors less than `drawing.align.snap` (5.08 mm) apart in x. Labels far apart on the sheet that merely share an x band are never paired, and larger offsets are taken as meant. A finding needs at least `aligned_min` (3) labels on one x and fewer off it than on it. It names each label that stands alone on another x. Two labels are no column, and labels that share another x are a column of their own, so neither is reported. The aligned edge is the anchor: the left end of left-justified labels, the right end of right-justified ones (`DRAW-28`). Only a label on a horizontal wire counts, because it can slide along it; a label straight on a pin or on a bus is left out. So is one whose wire bends or meets a pin before it reaches the column's x.

The defaults of `row_gap`, `aligned_min` and `drawing.align.snap` are chosen values, not taken from a standard.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-10"]`, or for one run with `--set DRAW-10.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-10.row_gap` | 7.62 mm | farthest apart in y two labels may be and still be neighbours in a column |
| `DRAW-10.aligned_min` | 3 | fewest labels on one x that make a column another label can be off |
| `drawing.align.snap` | 5.08 mm | offsets below this (and above zero) are near misses |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-10` reports on it.

### `draw-10_label_column`

<div class="berc-sheet" markdown>
![The test schematic draw-10_label_column](../../assets/schematics/draw-10_label_column.svg#only-light){ width="999" }
![The test schematic draw-10_label_column](../../assets/schematics/draw-10_label_column-dark.svg#only-dark){ width="999" }
</div>

```text
  suggestion DRAW-10 #me3   column of 4 labels at x 55.88, off it: label IN5 at x 57.15, label IN3 at x 58.42
                            sheet /, item label IN1, item label IN2, item label IN3, item label IN4, item label IN5, item label IN6
                            fix: put the labels' anchors on one x
```

<!-- berc:generated-end -->

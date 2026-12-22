# `DRAW-21` Sheets of one project on mixed paper sizes, or a sheet larger than A3

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The paper size of all sheets.

Zoom and print settings change from page to page; A2 and up does not print readably on a desk printer.

A sheet whose long side is over `long_max` or whose short side is over `short_max` is too large. The defaults let A3 and US Ledger (`B`) pass. The other sheets are compared with the most common size among them, and each sheet of another size is reported. Between equally common sizes, the one that comes first in the project is the reference, usually the root sheet's.

Portrait and landscape of one size count as one size. A custom size is compared in whole millimetres. A paper name KiCad does not know is left out.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-21"]`, or for one run with `--set DRAW-21.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-21.long_max` | 431.8 mm | longest a paper's long side may be: 420 mm on A3, 431.8 mm on US Ledger |
| `DRAW-21.short_max` | 297 mm | longest a paper's short side may be: 297 mm on A3 |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-21` reports on it.

### `draw-21_paper_sizes`

<div class="berc-sheet" markdown>
![The test schematic draw-21_paper_sizes](../../assets/schematics/draw-21_paper_sizes.svg#only-light){ width="1545" }
![The test schematic draw-21_paper_sizes](../../assets/schematics/draw-21_paper_sizes-dark.svg#only-dark){ width="1545" }
</div>

```text
  suggestion DRAW-21 #az9   the paper is A2, larger than 431.8 x 297 mm: a desk printer does not print it readably
                            sheet /Mechanical/
                            fix: split the drawing into sheets of A3 or smaller
  suggestion DRAW-21 #rmt   the paper is A4, but A3 on / and 2 more sheets
                            sheet /Power/
                            related: sheet /, sheet /Connectors/, sheet /MCU/
                            fix: set one paper size for every sheet in the page settings
```

DRAW-21 also fires on the test schematics of other checks: `draw-18_dense_sheet`.

<!-- berc:generated-end -->

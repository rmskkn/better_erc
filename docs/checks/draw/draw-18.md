# `DRAW-18` Sheet too dense to read at its paper size: split it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the paper size, the symbols and the boxes of all items.

**What it catches.** A sheet crowded with parts and with little paper left free.

**Why it matters.** A crowded sheet means long wires, colliding text and blocks that run into each other. A reviewer cannot check it against one datasheet in one pass.

**How to check.** Two numbers must both be above their limits. The first is the number of symbols per dm² of paper, power symbols aside. The second is the share of the area inside the frame that is drawn on: the area is divided into squares of 10 mm, the title block's left out, and a square counts when any item reaches into it, notes included. One number alone says little: rows of small parts read well at any count when paper is left around them, and a sheet of a few large blocks and notes can fill its paper and be clear.

The default limits leave a large MCU with its capacitors on one A3 sheet alone. A paper of unknown size is skipped.

The defaults of `density_max` (7) and `filled_max` (0.5) are chosen values, not taken from a standard.

**Fix.** Split the sheet by function, one block or interface per sheet, or take a larger paper up to A3 (`DRAW-21`).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-18"]`, or for one run with `--set DRAW-18.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-18.density_max` | 7 | most symbols per dm² of paper, power symbols aside, on a sheet that is also filled above `filled_max` |
| `DRAW-18.filled_max` | 0.5 | largest share of the 10 mm squares inside the frame that may hold something on a sheet above `density_max` |
| `drawing.frame.margin` | 12 mm | from the edge of the paper to the inner line of the frame, KiCad's default drawing sheet by default |
| `drawing.frame.title_width` | 108 mm | width of the title block in the bottom right corner of the frame |
| `drawing.frame.title_height` | 32 mm | height of the title block in the bottom right corner of the frame |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-18` reports on it.

### `draw-18_dense_sheet`

<div class="berc-sheet" markdown>
![The test schematic draw-18_dense_sheet](../../assets/schematics/draw-18_dense_sheet.svg#only-light){ width="1852" }
![The test schematic draw-18_dense_sheet](../../assets/schematics/draw-18_dense_sheet-dark.svg#only-dark){ width="1852" }
</div>

```text
  suggestion DRAW-18 #c57   40 symbols on A5 paper, 12.9 per dm² (more than 7), and 79 % of the area inside the frame is drawn on (more than 50 %)
                            sheet /Dense/
                            fix: split the sheet by function, or take a larger paper
```

<!-- berc:generated-end -->

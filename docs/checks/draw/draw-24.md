# `DRAW-24` Text smaller than 1.27 mm (fields, labels, pin names, notes): unreadable on a print of the sheet's paper size

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** Text sizes: the character height of every shown text on the sheet.

Below 1.27 mm text disappears when an A3 is printed on A4.

KiCad's default text size is 1.27 mm (50 mil). The limit is this default; a text of it printed at A3 on A4 is 0.9 mm high.

**Scope.** Symbol and sheet fields, pin names, labels, sheet pins, free text, text boxes and table cells. Hidden text, pin numbers and the title block are not checked. There is one finding per drawn thing: a symbol with twenty small pin names is one finding. Sizes are compared to 0.01 mm, and `DRAW-24.min_size` sets the limit.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-24"]`, or for one run with `--set DRAW-24.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-24.min_size` | 1.27 mm | least character height of a shown text |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-24` reports on it.

### `draw-24_small_text`

<div class="berc-sheet" markdown>
![The test schematic draw-24_small_text](../../assets/schematics/draw-24_small_text.svg#only-light){ width="1324" }
![The test schematic draw-24_small_text](../../assets/schematics/draw-24_small_text-dark.svg#only-dark){ width="1324" }
</div>

```text
  suggestion DRAW-24 #5qp   R2 text: Value 1.02 mm, smaller than 1.27 mm
                            sheet /, item R2 text
                            fix: set the text to 1.27 mm or larger
  suggestion DRAW-24 #v2n   U2 text: 5 pin names from 1.02 mm, smaller than 1.27 mm
                            sheet /, item U2 text
                            fix: set the text to 1.27 mm or larger
  suggestion DRAW-24 #kdq   label SMALL: height 1.02 mm, smaller than 1.27 mm
                            sheet /, item label SMALL
                            fix: set the text to 1.27 mm or larger
  suggestion DRAW-24 #grb   power GND: Value 1.02 mm, smaller than 1.27 mm
                            sheet /, item power GND
                            fix: set the text to 1.27 mm or larger
  suggestion DRAW-24 #r0f   text "Small print": height 1.02 mm, smaller than 1.27 mm
                            sheet /, item text "Small print"
                            fix: set the text to 1.27 mm or larger
  suggestion DRAW-24 #gc8   text box "A small note.": height 1.02 mm, smaller than 1.27 mm
                            sheet /, item text box "A small note."
                            fix: set the text to 1.27 mm or larger
```

<!-- berc:generated-end -->

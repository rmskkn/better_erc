# `DRAW-25` Hierarchical sheet without a meaningful name (`Sheet1`, `Untitled`), or two sheets with the same title

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The names and files of the hierarchical sheets.

The sheet name is the navigator entry, the PDF bookmark and the page title.

A name says nothing when it has no letter in it (`1`), or when it holds only generic words such as `Sheet`, `Page`, `Untitled` or `Schematic`, with or without a number or a single letter: `Sheet1`, `Untitled Sheet`, `Page B`. The default name of old KiCad versions, `Sheet` and eight hex digits, counts too.

Two sheets share a name when it is the same with case ignored and they are different files, wherever they are in the hierarchy. A sheet file placed several times is one drawing, so the sheets inside it may repeat their names. The titles in the title blocks are not compared: many projects put the name of the board there on every sheet.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-25` reports on it.

### `draw-25_sheet_names`

<div class="berc-sheet" markdown>
![The test schematic draw-25_sheet_names](../../assets/schematics/draw-25_sheet_names.svg#only-light){ width="1545" }
![The test schematic draw-25_sheet_names](../../assets/schematics/draw-25_sheet_names-dark.svg#only-dark){ width="1545" }
</div>

```text
  suggestion DRAW-25 #ve3   the sheets /Analog/Supply/ and /Digital/Supply/ have the same name and are different drawings
                            sheet /Analog/Supply/, sheet /Digital/Supply/
                            fix: give each sheet a name of its own, such as the block it serves
  suggestion DRAW-25 #ww5   the sheet name "Sheet1" does not say what is on the sheet
                            sheet /Sheet1/
                            fix: name the sheet after the function it holds
  suggestion DRAW-25 #ba1   the sheet name "Untitled Sheet" does not say what is on the sheet
                            sheet /Untitled Sheet/
                            fix: name the sheet after the function it holds
```

<!-- berc:generated-end -->

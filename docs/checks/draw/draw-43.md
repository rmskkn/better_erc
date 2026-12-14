# `DRAW-43` Sentence starting with a lower-case letter

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** Text, text boxes, table cells.

The first word of a text item, text box or table cell, of each paragraph in it, and of each sentence after a full stop starts lower case (a line that continues a sentence from the line before is not a start). Skipped: lines starting with a net name or reference known on the sheet, a unit or value (`mA`, `20u`, `nX`), code (a `.` directive, `i(`, `v(`) or a parameter name followed by `:` or `=`.

**Scope.** A single word (a table value, a case name) is no sentence.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-43` reports on it.

### `draw-43_sentence_capitals`

<div class="berc-sheet" markdown>
![The test schematic draw-43_sentence_capitals](../../assets/schematics/draw-43_sentence_capitals.svg#only-light){ width="716" }
![The test schematic draw-43_sentence_capitals](../../assets/schematics/draw-43_sentence_capitals-dark.svg#only-dark){ width="716" }
</div>

```text
  suggestion DRAW-43 #y62   text box "the first sentence. The ...": starts with the
                            sheet /, item text box "the first sentence. The ..."
                            fix: start each sentence with a capital letter
```

DRAW-43 also fires on the test schematics of other checks: `draw-11_vertical_label`, `draw-49_placeholders`.

<!-- berc:generated-end -->

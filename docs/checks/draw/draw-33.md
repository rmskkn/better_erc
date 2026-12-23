# `DRAW-33` Note laid out as a table in plain text (aligned columns, one `name: value` per line)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-26 |

**Missing:** `name = value` lists.

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** Texts and text boxes.

**What it catches.** A note that is a table typed as plain text: columns padded with spaces or tabs, or a list that gives the meaning of one number or code per line (a pinout, a truth table, a register value). One candidate per sheet, with all such notes.

**Why it matters.** Columns padded with spaces break in any other font or in a PDF; a KiCad table stays aligned.

**Example.** `1: Reserved`, `2: Low line`, `3: Return` under each other in one text.

**How to check.** Either `rows_min` lines or more, and at least half of the note, have a word that starts in one column, two of them after two spaces or more. Or `rows_min` lines in a row start with a decimal, hexadecimal or binary number and `:` or `=`, and at least half of them go on with `cell_words` words or fewer: longer ones are the sentences of a numbered list.

The defaults of `rows_min` (3) and `cell_words` (3) are chosen values, not taken from a standard.

**Fix.** Make it a table (Place > Table).

**Scope.** One value per line under a name (`Vin = 5 V`) is a parameter list and no table. Simulator directives are left out.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-33"]`, or for one run with `--set DRAW-33.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-33.rows_min` | 3 | fewest lines of a note that make a table |
| `DRAW-33.cell_words` | 3 | most words after the number of a line for it to be a table cell, not a sentence of a numbered list |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-33` reports on it.

### `draw-33_typed_tables`

<div class="berc-sheet" markdown>
![The test schematic draw-33_typed_tables](../../assets/schematics/draw-33_typed_tables.svg#only-light){ width="1039" }
![The test schematic draw-33_typed_tables](../../assets/schematics/draw-33_typed_tables-dark.svg#only-dark){ width="1039" }
</div>

```text
  suggestion DRAW-33 #js2   table typed as plain text: text "Pinout:" (4 lines for the codes 1 to 4), text box "Mode    Pull    Rate" (3 lines padded to one column)
                            sheet /, item text "Pinout:", item text box "Mode    Pull    Rate"
                            fix: make it a table (Place > Table): its columns stay aligned in any font
```

<!-- berc:generated-end -->

# `DRAW-31` Section of a sheet without a heading naming its function

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-26 |

**Missing:** one unheaded section on a sheet with other headings; whether a heading names the function.

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A sheet with two or more sections (groups of parts and wires separated by gaps of at least `drawing.section_gap`) that draw different circuits, and no heading anywhere on it. One candidate per sheet, with the first parts of each section.

**Why it matters.** A heading says what a group of parts is before the reader works it out; without it the sheet is a puzzle.

**How to check.** Sections are clusters of symbols, labels and wires closer than the section gap, with `parts_min` parts or more. Sections with the same number of parts of each kind are taken for one circuit drawn several times and need no heading of their own. A heading is a free text of `drawing.group_heading_size` or larger, or a bold one outside a note box; a cost line is none.

The default of `parts_min` (4) is a chosen value, not taken from a standard.

**Fix.** Put a heading above each section that names its function.

**Scope.** A sheet with any heading is quiet: one heading may stand for several groups, so a single section without its own is not reported. Whether a heading names the function is for the reader to judge.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-31"]`, or for one run with `--set DRAW-31.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.section_gap` | 10 mm | gap that separates two sections |
| `DRAW-31.parts_min` | 4 | fewest parts of a group that count as a section |
| `drawing.group_heading_size` | 1.905 mm | height of a group heading inside a section |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-31` reports on it.

### `draw-31_no_headings`

<div class="berc-sheet" markdown>
![The test schematic draw-31_no_headings](../../assets/schematics/draw-31_no_headings.svg#only-light){ width="1411" }
![The test schematic draw-31_no_headings](../../assets/schematics/draw-31_no_headings-dark.svg#only-dark){ width="1411" }
</div>

```text
  suggestion DRAW-31 #c0y   2 sections and no heading that names one: R1, R2, R3 and 1 more; R5, R6, R7 and 2 more
                            sheet /
                            related: part R1, part R2, part R3, part R4, part R5, part R6, part R7, part R8, part R9
                            fix: put a heading above each section that names its function
```

DRAW-31 also fires on the test schematics of other checks: `draw-10_label_column`, `draw-40_carried_cluster`.

<!-- berc:generated-end -->

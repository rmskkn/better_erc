# `DRAW-26` Sheet with calculated parts (feedback divider, current-set resistor, filter, timing) and no note that gives the calculation or the reason

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | judgement, depends on NET-23, NET-26 |

**Missing:** setting resistors and filters; whether the note explains the value.

**Data it needs:** drawing geometry, passive roles.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry), what each passive is for.

**What it catches.** A sheet with parts whose value comes out of a calculation (a feedback, reference, ADC or other voltage divider, the resistors that set an amplifier's gain, a timing part) and no note on it that could be the reason for any value. One candidate per sheet, with the parts by role.

**Why it matters.** A value without its calculation gets "fixed" in the next revision.

**How to check.** The sheet's notes are its free texts below the heading size, its text boxes and its table cells; cost lines do not count. The sheet is quiet as soon as one note names one of the calculated parts, gives a number with a unit (`3.3 V`, `10k`, `20 dB`, `1 %`), a result (`Gain = 50`, `Gain: 50`) or a ratio (`1:6`), or points at a note kept elsewhere (`N4`). Whether such a note really explains the value is for the reader to judge. A role that rests on the shape of the circuit alone is left out.

**Fix.** Add a note beside the parts with the formula and its result, or the reason for the value.

**Scope.** Resistors at a set or limit pin are left out, as a datasheet often states their one value, and so are filters. A quantity in a note about something else on the sheet also keeps it quiet.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-26"]`, or for one run with `--set DRAW-26.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-26` reports on it.

### `draw-26_no_calculation`

<div class="berc-sheet" markdown>
![The test schematic draw-26_no_calculation](../../assets/schematics/draw-26_no_calculation.svg#only-light){ width="894" }
![The test schematic draw-26_no_calculation](../../assets/schematics/draw-26_no_calculation-dark.svg#only-dark){ width="894" }
</div>

```text
  suggestion DRAW-26 #vwv   no note on the sheet gives a number or names a calculated part: feedback divider R1, R2
                            sheet /
                            related: part R1, part R2
                            fix: add a note with the formula and its result, or the reason for the value
```

<!-- berc:generated-end -->

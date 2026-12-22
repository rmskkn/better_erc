# `DRAW-44` Two sections of a sheet closer than the section gap

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

A section is a heading (free text of `drawing.heading_size`, bold or not), its grouped Spec note, and the parts, power symbols and labels nearest below and right of that heading, up to `drawing.section.reach` left of it. A part farther left of the heading nearest to it belongs to the section of the part it is wired to, the closest one first, or without such a wire to the section of the part beside it. Wires run between sections and are left out of the boxes. Two section boxes less than `drawing.section_gap` apart are a finding.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-44"]`, or for one run with `--set DRAW-44.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.section_gap` | 10 mm | gap that separates two sections |
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |
| `drawing.section.reach` | 5.08 mm | how far left of its heading a section's parts may stand |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-44` reports on it.

### `draw-44_section_gap`

<div class="berc-sheet" markdown>
![The test schematic draw-44_section_gap](../../assets/schematics/draw-44_section_gap.svg#only-light){ width="733" }
![The test schematic draw-44_section_gap](../../assets/schematics/draw-44_section_gap-dark.svg#only-dark){ width="733" }
</div>

```text
  suggestion DRAW-44 #mm6   sections First (x 30.48..44.09 y 24.82..60.96) and Second (x 50.8..64.47 y 24.82..60.96) are 6.71 mm apart, less than 10
                            sheet /, item text "First", item text "Second"
                            fix: move the sections apart
```

<!-- berc:generated-end -->

# `DRAW-31` Section of a sheet without a heading naming its function

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on NET-26 |

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A sheet with two or more sections (groups of parts and wires separated by gaps of at least `drawing.section_gap`) where a section has no heading text above it: bold, larger than the body text, within one section gap of its top edge.

**Why it matters.** A heading says what a group of parts is before the reader works it out; without it the sheet is a puzzle.

**How to check.** Sections are clusters of symbol and wire boxes joined when closer than the section gap; whether the heading names the function is judgement, so better_erc lists sections without any heading.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

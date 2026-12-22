# `LAY-11` Small parts too close for hand assembly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Part positions and sizes, the assembly method from the project.

**What it catches.** 0402 and smaller parts placed closer together than a soldering iron or tweezers can work, on a board where the project plans hand assembly (prototypes, small series, rework).

**Why it matters.** Machine placement is happy with 0.2 mm gaps; a person with an iron is not. Dense clusters on a hand-built prototype take hours, bridge, and get damaged in rework. The extra space costs little on most boards.

**Example.** A prototype meant for hand assembly has its 0402 resistors and capacitors in a tight cluster around an IC, although there is free board area beside them. Spreading them out makes room for the iron and the tweezers.

**How to check.** For boards marked as hand-assembled, find pairs of small passives whose courtyard gap is below a set distance (around 0.5 mm) and report clusters.

**Fix.** Spread the parts where the layout allows; use 0603 where density is not the constraint.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

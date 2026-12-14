# `DRAW-16` Drawing fills too little of the sheet (paper too big for it) or runs into the frame or the title block

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-26 |

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry).

**What it catches.** A circuit covering under about 30 % of the usable area inside the frame, or any item outside the frame or over the title block.

**Why it matters.** A small drawing on a big sheet prints small; one under the title block loses parts in print.

**How to check.** The fill is measured on the circuit alone: symbols, wires, labels, section headings and Spec notes, without note boxes, tables and free text, which are often parked in a column and would make a cramped circuit look like a full sheet. The frame and title block test takes every item.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

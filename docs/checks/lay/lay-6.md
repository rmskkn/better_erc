# `LAY-6` Polarized part without a pin-1 mark on the silk

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Footprint silk graphics and their position on the board.

**What it catches.** A polarized part or an IC on the board with no visible pin-1 or polarity mark on the silkscreen: missing in the footprint, hidden under the part body, covered by another part, or removed by silk clipping at the solder mask.

**Why it matters.** The mark is what assembly operators and inspection compare the part against. Without it, a rotated IC or reversed diode is only found at power-up, sometimes with damage. `LIB-9` fixes the footprint; this check looks at the finished board, where a mark can still vanish under a neighbour or get clipped away.

**Example.** An IC has its pin-1 text only on a mechanical layer, so the assembled board shows nothing. Two diodes on the same board use two different dot styles, and an optocoupler has no mark at all.

**How to check.** For each polarized footprint, find silk graphics near pad 1 (or the cathode) that are outside the part's body outline and not covered by another courtyard, and not clipped by the solder mask opening.

**Fix.** Add or move the mark outside the body, one style per board; a `1` next to it on dense boards.

**References.** KLC F5.1 (polarity marking / pin-1 designator; "the marking must be visible after board assembly").

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

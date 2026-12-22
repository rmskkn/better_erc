# `LIB-9` Footprint without a pin-1 or polarity mark

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Footprint graphics (silk and fab layers).

**What it catches.** A footprint of a polarized or orientation-sensitive part (IC, diode, LED, electrolytic, connector) with no pin-1 or polarity mark on the silkscreen, or no bevel or arrow on the fabrication layer that assembly drawings are made from.

**Why it matters.** Without a mark, the person or the inspection camera that checks orientation has nothing to compare against: rotated ICs and reversed diodes pass inspection and the board is dead or burns at first power. Marks hidden under the part body are just as useless after placement. Since the mark lives in the library footprint, every board that uses the footprint inherits the gap; `LAY-6` checks the board, this check fixes it at the source.

**Example.** An IC has its pin-1 text on a mechanical layer only, so the assembled board shows nothing; diodes on the same board use inconsistent pin-1 marks; an optocoupler has no pin-1 mark at all.

**How to check.** For footprints of polarized parts, look for silk graphics near pad 1 (or the cathode pad) outside the part body, and a pin-1 feature on the fab layer. A heuristic, so it reports candidates for review.

**Fix.** Add the mark per KLC F5.1 (a filled chevron for SMD, a bar for diodes, `+` for polarized capacitors, placed so it stays visible after assembly) and the bevel or arrow on the fab layer per F5.2.

**References.** KLC F5.1 (silkscreen: polarity marking / pin-1 designator), F5.2 (fabrication layer: pin-1 location).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

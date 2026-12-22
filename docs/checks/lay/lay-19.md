# `LAY-19` Assembly drawing without marking codes

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on CFG-5 |

<!-- berc:facts-end -->

**Looks at.** Parts that look alike (same package, different MPN), their marking codes, the assembly drawing.

**What it catches.** An assembly drawing that does not give the top marking of parts that are hard to tell apart: several SOT-23 or SOT-23-5 parts with different functions, diodes in one package with different ratings.

**Why it matters.** A SOT-23 carries a two- or three-letter code, not the part number. If three different SOT-23 ICs sit next to each other, the person who checks the assembly (or reworks a board) cannot tell from the drawing which one belongs where, and swapped parts survive inspection.

**Example.** A board has three ICs in small SOT-23 style packages, and the assembly drawing gives only their designators. With the marking code of each part on the drawing, the board can be checked by eye.

**How to check.** better_erc can list candidates: parts that share a package but have different MPNs, with the marking codes from the part database. Whether the drawing shows them is a document review.

**Fix.** Put the marking codes on the assembly drawing's fab layer next to the parts, or in a table on the drawing.

**References.** KLC F5.2 (fabrication layer content).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

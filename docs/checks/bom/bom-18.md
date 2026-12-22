# `BOM-18` Parts of the vendor's typical application or reference design left out without a stated reason

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on part data (typical application circuits; no FEATURES id yet |

<!-- berc:facts-end -->

**Looks at.** The vendor's typical application per part, intent.

**What it catches.** A part whose datasheet's typical application or the vendor's evaluation board has components (filter capacitors, a bootstrap cap, a snubber, pull-ups on config pins) that the design does not, with no note why.

**Why it matters.** The typical application is what the vendor tested. Leaving a part out can be right (the EVK covers options the design does not use), but it must be a decision; unexplained omissions are where a part that "should work" does not.

**Example.** A USB hub's filter capacitors on CRFILT and PLLFILT, 1 µF, are fitted in one variant and DNP in another, as on the vendor's evaluation board, while the vendor's checklist asks for 1 µF. With no reason stated, a reviewer cannot tell which is right.

**How to check.** A comparison against the typical application, done by a person or an LLM from the datasheet; better_erc can list a part's pins and what hangs on them next to the datasheet's circuit.

**Fix.** Fit the part, or write the reason on the sheet next to it.

**References.** The part's datasheet (typical application) and evaluation board schematic; catalogue `RAIL-16`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

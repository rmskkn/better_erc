# `DBG-12` Spot potentially useful 0R series resistors (AI?)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | judgement, depends on netlist (candidates only |

<!-- berc:facts-end -->

**Looks at.** Intent of each net.

**What it catches.** Places where a 0 Ω footprint would make a later fix cheap, beyond the fixed rules of `DBG-9`, `DBG-10` and `DBG-11`: a signal that may need inverting, a strap that may need the other level, a level shifter that may need bypassing.

**Why it matters.** The cheapest rework is fitting or removing a part that is already on the board. Which nets are uncertain is a judgement on the design's risk, not a rule: a new part, an unclear datasheet, a protocol the team has not used.

**Example.** A board has unpopulated 0 Ω footprints that bypass its TXS0102 level shifter. When the shifter turns out to be weak for push-pull signals, the bypass is the obvious fallback.

**How to check.** better_erc can list candidates (nets through a translator, straps, nets between a new part and the MCU) for a reviewer or an LLM to rank; the decision stays with a person.

**Fix.** Add the footprints the reviewer picks, DNP by default where the straight path is the expected one.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

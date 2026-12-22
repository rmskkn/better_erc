# `IO-4` Assume IO pins are high/low/Z by default and look for bugs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-9, NET-10 |

<!-- berc:facts-end -->

**Looks at.** Per-pin reset state, signal following.

**What it catches.** Consequences that only appear once the controller's pins are taken at a specific default: what happens downstream if every GPIO is high-Z, or high, or low, at the same time.

**Why it matters.** A board where each enable has a pull can still combine them badly: two pulls that each choose "on" for a different source of the same rail, a mux whose select and enable defaults route a 5 V line into a 3.3 V port. Walking the board in each default state finds these before the smoke does.

**Example.** A chain of shift registers drives 32 enables. "All zeros" is safe for all but one, whose zero turns a 3.3 V reference source on, so a cleared chain plus one wrong bit puts VBUS and 3.3 V on the same reference rail together.

**How to check.** Assign each controller IO a default (Z per `NET-9`, then high, then low), propagate through pulls, FETs and logic (`NET-10`) and evaluate the resulting rail and switch states (`NET-8`) against conflicts: two sources on one rail, a switch closed into an unpowered domain.

**Fix.** Pulls and logic chosen so that the "nothing is driven" state is a known safe state.

**References.** SCBA004E §4-5 (bus control and pulls); AoE3 chapter 12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

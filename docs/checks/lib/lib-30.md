# `LIB-30` Dropped: `mx3:` Datasheet link out of step with the MPN fields

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | easy |

<!-- berc:facts-end -->

**Looks at.** Nothing: the check is dropped and never runs.

**Why it was dropped.** The check and its fix `berc fix datasheet-links` served only the `mx3:${Mpn1} ${Mpn2}` Datasheet links. The KiCad fork's datasheet handler now passes the symbol's Mpn fields to `mx3 d` itself, so the links are gone and the check is mx3-specific.

**What replaces it.** Nothing in berc. A `Datasheet` that is a vendor URL or empty is judged by the other `LIB` checks as before.

The ID `LIB-30` is never reused.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `DBG-9` Suggest DNM 0R bypasses on power switches

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-5` |

<!-- berc:facts-end -->

**Looks at.** Power switches (load switches, eFuses, FET switches; `NET-5` sources and switches).

**What it catches.** A load switch, eFuse, ideal-diode or discrete FET switch between two rails with no unpopulated 0 Ω footprint across it.

**Why it matters.** Power switches are where bring-up gets stuck: the control signal comes from firmware that does not run yet, the part trips on inrush, or its current limit is set wrong (`RAIL-6`). A bypass footprint lets the downstream circuit be brought up while the switch is debugged, and keeps a board usable when the switch was the mistake.

**Example.** The 5 V supply of a header goes through a MOSFET switch on a USB hub board. A hard turn-on into a capacitive load resets the hub until a 10 Ω resistor in the wire cures it (`SEQ-6`). A footprint across the MOSFET allows the bench test of the load without the switch.

**How to check.** Parts recognised as power switches between two rails (`NET-5`), and whether a resistor footprint connects the same two nets.

**Fix.** A DNM 0 Ω (sized for the current, 0805 or larger) or a solder jumper across the switch.

**References.** The switch's datasheet (current limit and turn-on slew).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

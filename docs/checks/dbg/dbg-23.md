# `DBG-23` Spare GPIOs not brought to pads or a header for bodges and debug

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-7`, `NET-12` |

<!-- berc:facts-end -->

**Looks at.** MCU pins classed as GPIO (`NET-7`), unconnected pins.

**What it catches.** An MCU with free GPIOs that are left unconnected under the package, with no pad, test point or header.

**Why it matters.** A free GPIO on a pad is the material of every rework: a wire to a signal the design forgot, a scope trigger from firmware, a timing measurement, a second UART. On a QFN, an unrouted pin is out of reach.

**Example.** The reset of a USB hub is wired to PF2 of an STM32G0, which is the MCU's NRST. The rework cuts the trace and wires the reset to the only free pin of the MCU. If that pin is unrouted under the QFN, the fix needs a respin.

**How to check.** GPIO-class pins of programmable parts with no net (or a one-pin net) and no test point.

**Fix.** Route spare GPIOs to test points or a 2.54 mm header footprint, and tie their default in firmware (`WIRE-8`, `WIRE-9` for unused pins).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

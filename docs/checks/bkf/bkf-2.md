# `BKF-2` General case: IO across two power domains

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Power states (`NET-8`), each pin's supply domain.

**What it catches.** Any net that joins pins of two power domains, in any power state where one domain is on and the other off, regardless of which side drives: the general form of `BKF-1`, including bidirectional pins, pulls and passives.

**Why it matters.** The protection diodes of the off side do not care about pin direction. Whatever holds the net high (an output, a pull-up, a bus) feeds the off rail through them, limited only by the series resistance. On the off side the rail creeps up to a level where some parts run and others do not.

**Example.** The 5 V supply of an analog input buffer has no source at all, because a ferrite from the USB 5 V rail is missing. The followers' inputs sit on external IO, UART RX and I2C lines through 255 Ω to 1.25 kΩ, so whatever the connected device drives high powers the TLV9004 buffers through their input clamps.

**How to check.** For each power state, nets with pins of an on domain and an off domain; report the path (pin, series resistance) and the current it allows.

**Fix.** Keep the two domains on together, isolate with Ioff buffers or switches, or add enough series resistance that the clamp current stays below what the off rail's leakage drains (and below the part's injection limit).

**References.** SLAA689 §1, §3.1.2 "Power Supplies With Limited Current-Sinking Capability" (injected current lifts the rail); AN4899 §6.2 "Cross-voltage domains leakage", §6.3 "Voltage protection when no VDD is supplied".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

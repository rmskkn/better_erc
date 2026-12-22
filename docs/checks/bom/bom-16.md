# `BOM-16` Tolerance missing or loose on a part in a precision role

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-7`, `RPT-6`, MPN decoding |

<!-- berc:facts-end -->

**Looks at.** Part roles (feedback divider, ADC reference divider, sense resistor; `NET-7`), tolerance (field or MPN).

**What it catches.** Resistors in a role where their tolerance sets an accuracy (regulator feedback, ADC reference or input divider, current-sense shunt and its gain resistors) with no tolerance given, or 5 % where 1 % or better is needed.

**Why it matters.** The output of a regulator is its reference times the divider ratio: a ±1 % reference with two ±5 % resistors can be off by about ±10 % in the worst case. TI's SLVAFE6 shows the same arithmetic in the small: two 1 % resistors turn a ±1 % fixed-output converter into a ±1.3 % one. Without a tolerance in the BOM the buyer picks the cheapest.

**Example.** Analog inputs scale 0-5 V into a 3.3 V ADC with 13.7 kΩ / 26.7 kΩ dividers (×0.661): the tolerance of these resistors goes straight into the measurement error of every channel.

**How to check.** Find dividers into regulator FB pins and ADC inputs, and shunts with their amplifiers; read the tolerance from the field or the MPN; flag missing and loose ones.

**Fix.** 1 % (or 0.1 % for measurement) in precision roles, stated in the value or MPN; compute the error budget per SNVA112A.

**References.** SNVA112A §3 (worst-case approach); SLVAFE6 §2 (two 1 % resistors: ±1 % to ±1.3 %).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

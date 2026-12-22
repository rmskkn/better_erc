# `BKF-5` Backfeed through LDOs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-5 |

<!-- berc:facts-end -->

**Looks at.** Power states, regulators, reverse-current data.

**What it catches.** An LDO whose output can be higher than its input in some state: the output is held up by a backup source, by an external supply on a connector, or by a large output capacitance while the input collapses.

**Why it matters.** A PMOS pass element has a body diode from output to input; with VOUT above VIN it conducts and the output feeds the input rail. TI limits the reverse current of parts like the TPS7A02 to 5 % of the rated current; many LDOs have no blocking at all. The rail upstream sees the LDO's load, and the LDO can be damaged.

**Example.** A connector pin can feed the `+VREF` rail from outside while the board's own sources are off. An adjustable LDO for `+VREF` then needs either a back-to-back PMOS pair behind it or reverse-current blocking with its enable off: a plain LDO would let the external level feed back into the board's supply.

**How to check.** LDOs whose output net has another source or a connector pin (`NET-5`, project data); report the states where VOUT can exceed VIN, unless the part has reverse-current blocking.

**Fix.** An LDO with reverse-current protection, a Schottky in series with the output or input, or a back-to-back switch.

**References.** SSZT658 (reverse current through the pass FET's body diode; Schottky, second FET); TPS7A02 §7.3.2 "Active Discharge" (reverse current limited to 5 % of the rated current).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

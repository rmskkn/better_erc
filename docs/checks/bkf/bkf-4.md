# `BKF-4` Backfeed through MOSFETs in DC-DC converters

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on NET-8, NET-5 |

<!-- berc:facts-end -->

**Looks at.** Power states, the regulators and what else drives their outputs.

**What it catches.** A synchronous converter whose output can be held up by another source (a battery, a second supply ORed in, a large capacitor) while its input is off or falling.

**Why it matters.** The high-side FET's body diode connects the output to the input: a buck with a live output and a dead input powers its own input rail, and everything else on that rail, through the diode. With the controller still switching as VIN falls, the converter can also run backwards (current flows from output to input through the low-side FET) and the reverse current can destroy the low-side FET.

**Example.** A 12 V → 5 V synchronous buck whose 5 V output is joined straight to a USB 5 V input, with no diode or switch between them. Unplug the 12 V supply with USB connected, and the 12 V rail, with every load on it, rises to about 4.3 V through the buck's high-side body diode.

**How to check.** For each regulator, other sources that reach its output net (`NET-5`); a finding when a power state has the output fed and the input off, unless the regulator's data says it blocks reverse current.

**Fix.** An ideal diode or a diode on the shared output, a converter with reverse-current blocking, or an input UVLO (EN divider) set above the output voltage so the converter stops before VIN falls to VOUT.

**References.** SLUA962 §2 "Reverse Current Forming Mechanism", §3 "Low-side MOSFET Failure Mechanism", §4 "Solutions" (input UVLO above VOUT); SLVAE57 §8 "ORing Power Supplies with Ideal Diode Controllers".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

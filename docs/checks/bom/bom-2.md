# `BOM-2` Capacitor voltage, size and dielectric report: find odd ones

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-5`, MPN decoding (no FEATURES id yet |

<!-- berc:facts-end -->

**Looks at.** Capacitance, voltage, size and dielectric (fields or MPN decoding), net voltage (`NET-5`).

**What it catches.** A table of capacitors by value, voltage rating, case size and dielectric, with the odd ones marked: one 100 nF in 0603 among 0402s, one 16 V part where all others are 50 V, an X5R among X7Rs, a Y5V anywhere.

**Why it matters.** Odd ones are usually unintended: a library part copied from another project, or a rating chosen without the net in mind. Class II ceramics also lose capacitance with DC bias, more in small cases and at a larger fraction of their rating: a 10 µF 6.3 V X7R 0805 can lose 35-65 % at rated voltage and 12-32 % at 3.3 V, depending on the vendor. A "10 µF" on a 5 V rail in 0603 may be 3 µF in the circuit (`RATE-16`).

**Example.** A board has a single 10 nF capacitor and a single 100 kΩ resistor, which another value already on the board might replace, and input capacitors at USB that may need a 50 V rating. A person finds these by reading the BOM line by line, which this report automates.

**How to check.** Collect the fields (or decode the MPN), group by value, and report outliers in voltage, size and dielectric; join with the net's voltage to flag ratings close to it.

**Fix.** Harmonise ratings and sizes where nothing speaks against it; size voltage and case for the DC-bias derating the circuit needs.

**References.** EPCI DC bias §2 (technical background), §3 (impact on designs); catalogue `RATE-1`, `RATE-16`.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

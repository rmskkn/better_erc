# `TEST-6` Clock, reset or enable net without a test point

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on `NET-7` |

<!-- berc:facts-end -->

**Looks at.** Clock, reset and enable pins (by name or role, `NET-7`), test points.

**What it catches.** Clock nets (crystal outputs, clock buffers, MCO), reset nets and enable or power-good nets with no test point.

**Why it matters.** "Does the oscillator run, is reset released, is the regulator enabled, is power-good high" are the questions of a board that does nothing; each is one probe touch with a test point and a hunt without one. A fixture can also hold a part in reset through the reset test point.

**Example.** A test plan measures the crystal oscillator's output with a frequency counter on one test point, pulls the MCU's reset low through another to check that the firmware reboots, and reads the buck converter's power-good on a third.

**How to check.** Nets on pins of clock, reset or enable role (names like `XOUT`, `CLKOUT`, `MCO`, `RST`, `EN`, `PG`, or pin roles from `NET-7`) with no test point.

**Fix.** A test point on each; for crystals, on the output side through a small series resistor or on a clock output the MCU can enable, so the probe's capacitance does not stop the oscillator.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

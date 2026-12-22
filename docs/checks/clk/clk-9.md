# `CLK-9` Crystal ESR and drive level vs the oscillator

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** Crystal ESR, C0, CL, drive level; oscillator gm.

**What it catches.** A crystal whose gain margin with the oscillator is under 5 (gm / gmcrit, with gmcrit = 4 · ESR · (2πF)² · (C0 + CL)²), or a crystal driven above its rated drive level with no series resistor.

**Why it matters.** Below a gain margin of 5 the oscillator may start in the lab and not in production or at temperature (AN2867 §3.4); where the datasheet gives Gm_crit_max instead, gmcrit must stay below it. Above the drive level the crystal ages fast or cracks; the fix is a series resistor at the oscillator output (AN2867 §3.5).

**Example.** Raspberry Pi pairs the RP2350's oscillator with a 50 Ω ESR crystal and a 1 kΩ series resistor so a 3.3 V IOVDD does not overdrive it; at a lower IOVDD the same resistor leaves too little amplitude (RP2350 HW §4). A cheap 12 MHz crystal with 100 Ω ESR and the same 1 kΩ risks a slow or failed start.

**How to check.** Compute gmcrit from the crystal's part data and compare with the oscillator's gm or Gm_crit_max (part data of the controller, `NET-7`); check that a series resistor exists where the oscillator's drive exceeds the crystal's drive level.

**Fix.** A crystal with lower ESR or CL, the resistor value from AN2867 §3.5.3, or the vendor's recommended crystal.

**References.** AN2867 §3.4-3.5, §10; RP2350 HW §4-4.1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

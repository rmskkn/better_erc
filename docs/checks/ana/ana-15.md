# `ANA-15` Sense gain times shunt drop saturates or wastes the range

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on RPT-11, CFG-2 |

<!-- berc:facts-end -->

**Looks at.** Shunt value, amplifier gain (MPN), current range (project), ADC full scale.

**What it catches.** Shunt × gain × maximum current above the output swing or ADC full scale (the output clips below the current to measure), or so far below it that most of the ADC range is never used.

**Why it matters.** Clipping loses exactly the overload currents a protection function needs. The opposite case looks harmless but costs resolution and makes the amplifier's offset a large share of every reading: a 0.5 V swing on a 3.3 V ADC throws away nearly three bits.

**Example.** A 5 mΩ shunt with an INA181A2 (gain 50) gives 0.25 V/A. Centred on REF = 1.65 V, the output covers about ±6.6 A; for a ±5.5 A range that is about 20 % headroom, one LSB about 3.2 mA. Swap in the A4 (gain 200) by BOM mistake and the output clips at ±1.65 A.

**How to check.** Shunt value (parsed), gain from the amplifier's MPN suffix, REF voltage and output swing from the part, current range from the project (`CFG-2`), ADC full scale; compute both ends (`RPT-11`).

**Fix.** Pick shunt and gain variant together so the full current lands at 70-90 % of the output range; move REF for asymmetric bidirectional currents.

**References.** INA181 §8.1.2 (RSENSE and device gain selection, Equations 2-4), §7.4.4 (input differential overload); AN2834 §3.2.6.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `GND-2` Suggest a Y cap between isolated grounds

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Isolated ground pairs, capacitors between them.

**What it catches.** Two grounds separated by an isolation barrier with no capacitor between them.

**Why it matters.** Isolated DC/DC converters push common-mode current across the barrier through their transformer's interwinding capacitance at the switching frequency. Without a low-impedance return next to the converter, that current returns through the cables and the environment: a large antenna, and the usual reason an isolated board fails radiated emissions. A small safety-rated capacitor across the barrier, or stitching capacitance between planes, closes the loop locally.

**Example.** An isolated USB to CAN adapter with a Y capacitor across its barrier, between the USB ground and the isolated CAN ground, gives the common-mode current a short way back. A board with only the isolators and no capacitor across is the finding.

**How to check.** For each isolated ground pair (`GND-1`), look for a capacitor with one pin on each side; suggest one if none, and pass it to `GND-6` for its rating.

**Fix.** A Y-rated capacitor (typically hundreds of pF to a few nF), sized for the leakage current the application allows, or interlayer stitching capacitance in the PCB.

**References.** SLLA368 §4 (side 1-to-side 2 capacitor, stitching capacitance); SLLA353 (CIO); IEC 60384-14 (Y class).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

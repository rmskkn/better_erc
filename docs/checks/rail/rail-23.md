# `RAIL-23` Regulator symbol shared by siblings with different VFB or Vout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** MPN options of the BOM line, sibling data.

**What it catches.** A regulator symbol or BOM line whose orderable variants differ in feedback voltage, fixed output voltage, frequency or pinout, so the divider or the net was computed for another sibling than the one ordered.

**Why it matters.** Vendors sell families on one datasheet: 0.6 V and 0.8 V reference options, 1.8 V and 3.3 V fixed outputs, pins that are PG on one option and NC on another. The symbol says "RT5760" or "TLV702", the divider matches one sibling, and the BOM orders another.

**Example.** The AP64060 (VFB 800 mV, 2 MHz) and AP64062 (810 mV, 1.2 MHz) share a datasheet. The RT5760A/B have PG on pin 6, the RT5760C/D have it NC, so a BOM line that allows A, C and D mixes two pinouts. A 3.3 V LDO on a 1.8 V net (`RAIL-4`) is the same story with fixed outputs.

**How to check.** For each MPN option on the BOM line, decode its VFB / Vout / pin differences from the part data, recompute `RAIL-2` or `RAIL-4` per option; flag options that disagree.

**Fix.** Pin the BOM to the options that match, and put the deciding letter in the symbol's value.

**References.** AP64060 Electrical Characteristics (VFB per part); RT5760 Ordering Information and pin description; TLV702 §11.1.2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

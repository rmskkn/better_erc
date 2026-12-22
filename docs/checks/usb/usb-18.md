# `USB-18` CC or SBU protection that clamps in range or adds too much capacitance

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, IMP-6 |

<!-- berc:facts-end -->

**Looks at.** Protection part data (clamp, standoff, capacitance), capacitors on CC.

**What it catches.** A TVS or clamp on CC or SBU whose standoff is below the voltages the pin legitimately sees (CC carries up to 5.5 V as VCONN, a PD VBUS short needs ≥ 24 V standoff to survive), or a CC line whose total capacitance (controller, protector, external capacitor, TVS) falls outside the 200-600 pF of cReceiver.

**Why it matters.** A 5 V TVS on CC conducts on a 5.5 V VCONN and in a short to a 20 V VBUS it carries the whole supply until it fails short; a deep-snapback diode triggered by the ringing stays on. On the capacitance side, PD's BMC signalling is specified for 200-600 pF on CC: too much rounds the edges into errors, too little lets noise in. Both mistakes come from adding "one more ESD part" next to a port protector.

**Example.** A board has 330 pF on each CC line in front of a port protector and an STM32 UCPD pin. Adding the 390 pF that ST's AN5225 recommends next to it takes the line past 600 pF. A USB-C board using an ESDA6V1-class 6 V TVS on CC survives on a 5 V charger and dies the first time a 20 V VBUS shorts to CC.

**How to check.** For each CC/SBU protection part, its standoff and clamp voltage from the library against 5.5 V and 24 V; sum the capacitances on each CC net from the part data and capacitor values against 200-600 pF.

**Fix.** CC and SBU protection rated for 24 V standoff (or a port protector that does both), no deep-snapback parts; size the CC capacitor so the total stays inside 200-600 pF.

**References.** TPD6S300A §9.2.2.3 (CC line capacitance, cReceiver 200-600 pF from USB PD §5.8.6), §9.2.2.4 (24 V standoff, no deep-snapback diodes); AN5225 §14.1 (ESDA25L for 20 V, ESDA6V1 only for 5 V), §14.2 (capacitors on CC lines); Type-C Table 4-5 (VCONN 3.0-5.5 V), Table 4-40 (vCC-Clamp ≥ 2.9 V).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

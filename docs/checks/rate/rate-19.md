# `RATE-19` Parts on a PD-capable VBUS rated below 22 V

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** VBUS nets of ports that can negotiate PD, the voltage ratings of parts on them.

**What it catches.** Capacitors, FETs, TVS diodes, regulators and connectors on a USB-C VBUS that can carry Power Delivery voltages, rated below 22 V.

**Why it matters.** USB PD's standard power range has fixed supplies up to 20 V; with tolerance and transients VBUS goes above that. A board that "only uses 5 V" still sees 20 V if its own firmware, a PD controller, a pass-through to another port or a misbehaving charger negotiates it. Parts chosen for a 5 V VBUS (6.3 V and 10 V capacitors, a 6 V LDO, a 12 V TVS) fail at the first PD contract.

**Example.** A board passes the receptacle's VBUS through a MOSFET to a header pin. The host can negotiate 9 to 20 V, so the MOSFET, the input capacitors and whatever the header feeds must all be rated for 20 V plus margin, and a net name like `+5V` hides that (`NAME-8`).

**How to check.** Find VBUS nets of USB-C ports whose PD capability (a PD controller on CC, or the project) allows more than 5 V; list every part on those nets and compare its voltage rating from the part data with 22 V.

**Fix.** Parts rated 25 V or more (capacitors often 35-50 V for margin against bias and transients), or a switch that disconnects the 5 V-only parts above 5.5 V.

**References.** Wikipedia, USB hardware "USB Power Delivery" (fixed supply voltages up to 20 V).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

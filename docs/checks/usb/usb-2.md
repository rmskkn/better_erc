# `USB-2` No overvoltage protection on Type-C CC and SBU

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-10 |

<!-- berc:facts-end -->

**Looks at.** CC and SBU nets, protection part type (library).

**What it catches.** CC1, CC2, SBU1 or SBU2 of a Type-C connector reaching an IC pin with no part rated for a short to VBUS in between: no OVP switch (TPD6S300A, TCPP01/03, DPO2036 class) and no 24 V-capable clamp.

**Why it matters.** On a Type-C receptacle CC and SBU sit right next to VBUS (A4/A5 and B8/B9). A tilted plug, a bent contact, debris or a non-compliant cable can short them, and with USB PD VBUS may be 20 V. Ringing on a hot short can reach twice the settled voltage. A CC/PD controller or MCU pin rated 5.5 V dies, and with it the port. At 5 V only, most parts survive; the risk is real once the port negotiates more.

**Example.** A board routes CC and SBU of a PD-capable receptacle straight to MCU pins (UCPD on CC, SWD on SBU), with no port protector fitted. A CC or SBU short to a 20 V PD VBUS then lands on pins rated far below it.

**How to check.** Follow each CC and SBU net from the connector to the first IC pin; a part on the path must be of the OVP-switch class, or the IC pin itself must be rated for the highest VBUS the port can see (from the project or from a PD controller on the board).

**Fix.** A Type-C port protector on CC and SBU (TPD6S300A for both, TCPP01-M12 for sinks); for a 5 V-only port a series resistor plus a clamp may do, but say so.

**References.** TPD6S300A §8.3.1 (short-to-VBUS protection, 24 V DC, ringing to ~2×), §9.2.2.4; AN5225 §14.1 (ESD/EOS protection: 20 V-compliant parts for CC and SBU); Type-C Table 3-4 (pin positions).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

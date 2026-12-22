# `USB-7` More than one Rd or Rp on a CC line

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12, IMP-6 |

<!-- berc:facts-end -->

**Looks at.** CC nets, resistors, which IC pins terminate CC internally.

**What it catches.** Two terminations on one CC pin: a fixed 5.1 kΩ next to a PD controller or MCU (STM32 UCPD) that switches its own Rd on, two Rp, or an Rp and an Rd that can be on together.

**Why it matters.** The Rd and Rp values in the spec are the total resistance seen at the pin, including every internal and parallel path. Two Rd in parallel make ~2.55 kΩ, outside the 5.1 kΩ ±20 % window: the sink reads the advertised current one step low, and against a default-current Rp the voltage sits at the Ra threshold, so some sources see a powered cable and no sink. BMC messaging does not care about the DC level, but the port is out of spec and fragile.

**Example.** A receptacle has a fixed 5.1 kΩ Rd on both CC lines, so the board powers up from a C-to-C host with an unprogrammed MCU. The CC lines also reach the UCPD of an STM32, which switches its own Rd on together with its receivers, so enabling PD makes 5.1 kΩ ∥ 5.1 kΩ. Against a 56 kΩ default Rp that is ~0.22 V on CC, at the 0.2 V Ra threshold.

**How to check.** On each CC net count resistors to ground and to a rail, plus IC pins whose function includes CC termination (UCPD CCx, TCPC CC, port protectors with dead-battery Rd); more than one Rd or Rp that can be present together is a finding.

**Fix.** One termination per pin: either the fixed resistor (and no PD) or the controller's own Rd, with the dead-battery Rd of the controller or the port protector covering the unpowered case (STM32: DBCCx tied to CCx).

**References.** Type-C Table 4-27 note 2 and Table 4-28 note 2 (total resistance including internal and parallel paths), Table 4-29 (Ra 800 Ω-1.2 kΩ); AN5225 §11.3.1 (DBCC1/DBCC2, dead-battery Rd on UCPD).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

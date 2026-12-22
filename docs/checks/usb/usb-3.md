# `USB-3` Exposed SBU with a pull-down stronger than zSBUTermination

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, IMP-6 |

<!-- berc:facts-end -->

**Looks at.** SBU nets, resistance to ground, pin data of what SBU reaches.

**What it catches.** SBU1 or SBU2 of a port wired, outside an alternate mode, to a resistor or an input whose impedance to ground is below zSBUTermination (950 kΩ).

**Why it matters.** The standard allows SBU on a port without USB4 or an alternate mode to be either open or weakly pulled down, no stronger than 950 kΩ, "functionally equivalent to an open circuit". The partner may use SBU for liquid detection or try an alternate mode, and a strong pull-down looks like a load or like liquid. A port that uses SBU for its own purpose must also meet the USB Safe State (0-1.5 V common mode) while switching.

**Example.** A receptacle's SBU1 goes to PA14 of an STM32 (SWCLK and BOOT0), which carries a 100 kΩ pull-down for BOOT0 plus the STM32's own SWCLK pull-down: well under 950 kΩ, on a host-facing port that never enters an alternate mode. SBU left unconnected is compliant.

**How to check.** For each SBU net, the resistance to ground through resistors (and the pin's pull from the part data, where it has one); flag anything below 950 kΩ unless the project says the port enters an alternate mode.

**Fix.** Leave SBU open, or put a switch between SBU and the circuit that is off by default; use pull-downs of 1 MΩ or more where a defined level is needed.

**References.** Type-C §4.3 (SBU), Table 4-31 (zSBUTermination ≥ 950 kΩ), Appendix E Table E-1 (USB Safe State); AN5225 §8.1 (SBU open when no alternate mode).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `PIN-13` Reverse protection by a series diode on an input over about 1 A

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-2, RPT-2 |

<!-- berc:facts-end -->

**Looks at.** The series diode on the input, the input current.

**What it catches.** A series diode used as reverse polarity (or ORing) protection on an input that carries more than about an ampere.

**Why it matters.** The diode drops its forward voltage at the full load current: 0.4-0.7 V at a few amperes is watts of heat in a small package and that much headroom taken from the regulator behind it, which on a low input (a cranking battery, 5 V USB) can be the difference between regulating and not.

**Example.** TI's comparison: a 2 A load through a series diode dissipates about 1.4 W. The same 2 A through a PMOS of 20 mΩ drops 40 mV and dissipates 80 mW. A 1N5819W diode-OR that only carries the input current of a small 3.3 V buck, a few hundred milliamperes at most, is fine as it is.

**How to check.** A series diode on an input (`PIN-1`), its forward voltage from the MPN, the input current from the project or a consumption report (`CFG-2`, `RPT-2`); suggest above 1 A or a project limit on dissipation.

**Fix.** A PMOS with its gate pulled to ground through a resistor and clamped by a zener (`PIN-17`), or an ideal-diode controller with an NMOS (LM74700-Q1).

**References.** SLVA862A §2 (2 A gives about 1.4 W in the diode); SLVAE57 §2 (drawbacks of Schottky diodes), §4.1 (PMOS); SLVA139 Table 1.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

# `PAS-1` Passive on a pin does not meet the selection its datasheet states

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, CFG-6, NET-23 |

<!-- berc:facts-end -->

**Looks at.** The part's `required` selection constraints, the technology and parameters of the passive on the pin.

**What it catches.** A capacitor, resistor or inductor on a pin whose datasheet asks for a kind of part (a technology, a dielectric, an ESR window, a tolerance, a TCR, a termination), when the part fitted does not meet it and no more specific PAS, RATE, RAIL or DEC check covers that parameter.

**Why it matters.** Datasheets say these things in prose ("use X5R or X7R", "a low-ESR ceramic", "ESR between 0.1 and 1 Ω", "a 1 % resistor") and a schematic review reads them once, if at all. A part that meets the value but not the kind passes every value check and fails on the bench or in the field.

**Example.** An STM32's VCAP pin with a 2.2 µF Y5V capacitor: the value is right, the datasheet asks for a low-ESR ceramic whose capacitance holds; or a regulator's COMP pin with an electrolytic where the datasheet asks for a ceramic.

**How to check.** For each `required` entry of each part, find the passives that match its topology (`between`, `series`, `on`), resolve their parameters, and evaluate every selection constraint; constraints whose parameter has its own check report there (leakage under `PAS-2`, dielectric under vibration under `PAS-8`, TCR under `PAS-22`, an LDO's ESR window under `RAIL-8`), the rest here. The finding quotes the datasheet sentence and page from the constraint's `source`.

**Fix.** Fit a part of the kind the datasheet asks for, or waive with the reason the datasheet's condition does not apply.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

---
id: RPT-26
title: Passive calculators
status: done
summary: "Passive calculators: leakage, electrolytic life, resistor drift, NTC self-heating, pulse energy; shared by the PAS and RATE checks."
code:
  - erc_calc/src/passive.rs
  - erc_calc/tests/it/passive.rs
---

Calculation `passive` of `erc_calc`. One entry for each part and circuit:

- `C1 life`: an aluminium electrolytic at the highest ambient temperature, by the formulas of RATE-26. The input
  `ripple` adds the heat of the ripple current.
- `C1 leakage`: a capacitor whose maker limits its leakage, or in a role that a leakage upsets (PAS-2, PAS-3).
- `R1 drift`: a resistor that sets or measures something, by temperature and age (PAS-22).
- `TH1 self-heating`: an NTC thermistor that divides a voltage with resistors, at 25 °C and where it is highest
  (PAS-28).
- `R1 charges +48V`, `R1 discharges +12V`: the energy, power and length of the pulse against the maker's curve
  (RATE-27).
- `R1 snubber`: the heat in the resistor of an RC snubber at a converter's switching node.

The input `part` works out one part whatever its role. The formulas of leakage, drift and thermistors are those of the
checks (`erc_analysis::calc`). The checks keep their own circuit searches, because `erc_calc` does not depend on
`erc_checks`.

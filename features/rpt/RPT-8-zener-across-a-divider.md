---
id: RPT-8
title: Zener across a divider
status: done
summary: "Zener in parallel with a voltage divider: offset graph."
code:
  - erc_calc/src/zener.rs
  - erc_calc/tests/it/zener.rs
---

Each zener or TVS from the tap of a divider to the ground has an entry, also behind a series resistor at the pin: the shift of the voltage, the current of the diode, and the top voltage at which the diode takes over. The curves show the shift and the voltage over the top voltage.

A datasheet states the leakage as a limit, so the shift is that of the worst diode. The divider of a feedback pin has no entry: there the regulator holds the tap, and the leakage raises its output.

The part data has no key for the leakage and the test current of a diode. The inputs `leakage` and `leakage_volts` give the leakage; without them the shift is unknown and the curves show an ideal diode. The test current is assumed unless `test_current` gives it.

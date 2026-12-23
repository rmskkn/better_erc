---
id: RPT-6
title: Voltage dividers
status: done
summary: "Voltage dividers: ratio, coefficient, tap voltage, and the highest voltage a chain of resistors takes."
code:
  - erc_analysis/src/divider.rs
  - erc_calc/src/divider.rs
  - erc_calc/tests/it/divider.rs
---

The figures have the ends that the tolerances allow. The highest voltage is held against the working voltage and the power of each resistor and against the pins on the tap. `berc calc --only divider` and the Calculations page show them.

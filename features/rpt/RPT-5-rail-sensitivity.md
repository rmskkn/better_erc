---
id: RPT-5
title: Rail sensitivity
status: done
summary: Rail sensitivity, such as a battery on 3V3 going down to 3 V or lower.
code:
  - erc_calc/src/sag.rs
  - erc_calc/tests/it/sag.rs
---

For each supply, the table lists what stops first while it falls: the lowest supply voltage of each part, the lockout of each converter, a divider on an enable, and the voltage at which a linear or buck regulator no longer holds its output. Limits behind regulators and diodes are carried back to the supply. A curve shows the rails behind it. `berc calc --only sag` and the Calculations page show them.

A part whose data states no lowest voltage is named with the reason.

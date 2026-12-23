---
id: SEQ-9
title: Output capacitors not discharged at power-off for a part that needs a full power-on reset
status: wip
summary: Output capacitors not discharged at power-off for a part that needs a full power-on reset.
code:
  - erc_checks/src/seq/seq_9.rs
---

Missing: parts without `power_off_volts`, load switches without `output_discharge`, the current of the loads.

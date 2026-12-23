---
id: RPT-19
title: Revision resistors
status: done
summary: Revision resistor calculator (table to alpha or numeric value).
code:
  - erc_calc/src/revision.rs
  - erc_calc/tests/it/revision.rs
---

Each divider that an IC reads on a net named after the revision (`BOARD_ID`, `HW_REV`, `RID_REV`) has an entry: its voltage and the revision that this stands for. The input `net` takes a divider with another name. A table gives the resistor, the voltage and the ADC codes for each revision, named by letters or numbers, with the margin to the next one at the worst tolerances.

The table is a proposal: equal windows of the ADC range, which the firmware has to use too. The schematic states neither the number of revisions nor the windows of existing firmware. A resistor whose value is left open gives the table, with the revision unknown.

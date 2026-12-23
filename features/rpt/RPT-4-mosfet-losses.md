---
id: RPT-4
title: MOSFET losses
status: done
summary: DC-DC power MOSFET losses.
code:
  - erc_calc/src/dcdc.rs
  - erc_calc/tests/it/dcdc.rs
---

The entry of each converter with MOSFETs outside it has their losses: in the on-resistance, in switching, in the gate and in the body diode during the dead time. The switching time and the dead time are inputs, because no part data state them. The losses leave out the reverse recovery and the output capacitance. A MOSFET behind a separate gate driver is found only when the controller has a pin on the switching node.

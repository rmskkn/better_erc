---
id: RPT-3
title: DC-DC report
status: done
summary: "DC-DC: input and output caps, inductor value, saturation current."
code:
  - erc_calc/src/dcdc.rs
  - erc_calc/tests/it/dcdc.rs
---

Each step-down or step-up converter with its inductor on the board has the current in the inductor against its saturation current, the inductance for the usual ripple, the ripple voltage and ripple current of its capacitors, and the losses of the inductor and the diode. Buck-boost, inverting and SEPIC converters are left out with a note. A converter with several phases has no figures for its capacitors. `berc calc --only dcdc` and the Calculations page show them.

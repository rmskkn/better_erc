---
id: RPT-7
title: Divider bandwidth
status: done
summary: "Divider with a capacitor: corner frequency, pass-band gain, gain and phase over frequency."
code:
  - erc_calc/src/filter.rs
  - erc_calc/tests/it/filter.rs
---

A capacitor beside the lower resistor gives a low-pass, one from the signal into the tap a high-pass, one beside the upper resistor a step between two gains. A resistor to a rail with a capacitor to ground and no second resistor is no divider: a reset delay, a strap, a pull-up.

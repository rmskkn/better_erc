---
id: RPT-10
title: Op-amp report
status: done
summary: "Op-amp: gain, mode, rail-to-rail, leakage, offset, transfer function."
code:
  - erc_calc/src/opamp.rs
  - erc_calc/tests/it/opamp.rs
---

Each op-amp stage gets its mode, gain, noise gain, corners, bandwidth, output offset, shift by input current, and the ranges of its output and input, with the transfer curve and the gain over the frequency. `berc calc --only opamp` and the Calculations page show them.

The part data has no key for the offset voltage and the gain-bandwidth product: they come from the inputs `offset` and `gbw`. The input current is the `leakage` of the pins or the input `bias`. The bandwidth of a transimpedance amplifier also needs the input `capacitance`, that of its source and of the op-amp's input. Comparators, oscillators, loops through a transistor, and unused channels get a note with the reason instead of an entry.

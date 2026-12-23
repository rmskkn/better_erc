---
id: RPT-1
title: Decoupling per net
status: done
summary: Decoupling capacitance per net, derated at working voltage.
code:
  - erc_calc/src/decoupling.rs
  - erc_calc/tests/it/decoupling.rs
---

One entry for each rail with a capacitor to its ground: the values added up, what is left at the rail voltage, and the most that can be left. The bias curve of a part file gives the loss of a capacitor. A ceramic without one is assumed to lose 50 % at its rated voltage, as in `DEC-6`; the input `bias_loss` changes that.

- Nets behind 0 Ω resistors, closed jumpers and net ties are one rail. A bead, an inductor, a resistor or a fuse parts two rails.
- Capacitors on signals, between rails, in series with a resistor, or to a ground that is not the rail's do not count.
- A rail that supplies a part and has no capacitor is named in a note.

Limits: the number of elements of a capacitor array is not read, so such a rail has no sum. Temperature and age are not in the figures.

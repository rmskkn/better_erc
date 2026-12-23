---
id: RPT-14
title: Logic truth tables
status: wip
summary: "Logic ICs: truth tables across several ICs."
code:
  - erc_calc/src/logic.rs
  - erc_calc/src/logic/parts.rs
  - erc_calc/src/logic/wiring.rs
  - erc_calc/tests/it/logic.rs
---

Missing: decoders (138, 139), multiplexers (157) and AND-OR gates; octal buffers with one enable for several gates; the
configurable gate 1G58, because the function table of its datasheet contradicts its neighbours; type numbers outside the
74 and 4000 series (`NC7SZ08`) where no description names the gate.

`berc calc logic` gives an entry for each group of gates, buffers and inverters that drive each other, on one net or
through series resistors. Gates that only share an input are separate entries. An entry has:

- the function of each output as a formula of the inputs,
- the truth table, with the nets between the gates, for up to six inputs,
- the table of the gates with what each does.

A gate's function comes from the type number in the MPN. Without an MPN, the value, the symbol and the description have
to agree. Open-drain and tri-state outputs give `Z` where nothing drives the net, and a pull-up makes several open-drain
outputs an AND. An input on a rail, a ground or a pull alone is fixed and is no column. A latch has its set and reset
levels, and is unknown where it holds.

Flip-flops, registers and counters are out: their outputs depend on what was before.

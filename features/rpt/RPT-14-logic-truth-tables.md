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
74 and 4000 series (`NC7SZ08`) and less common ones in them (1G332, 37, 40, 136, 7002, 7003, 1T57, 1T97, 1T98, 4030,
4068, 4078) where no description names the gate.

`berc calc logic` gives an entry for each group of gates, buffers and inverters that drive each other, on one net or
through series resistors. Gates that only share an input are separate entries. An entry has:

- the function of each output as a formula of the inputs,
- the truth table, with the nets between the gates, for up to six inputs,
- the table of the gates with what each does.

A gate's function comes from the type number in the MPN. Without an MPN, the value, the symbol and the description have
to agree. Open-drain and tri-state outputs give `Z` where nothing drives the net, and a pull-up makes several open-drain
outputs an AND. A latch has its set and reset levels, and is unknown where it holds.

An input on a rail, a ground or a pull alone is fixed and is no column. A pull behind a series resistor and less than
five times as large fixes the level or leaves it unknown. A pull to a rail that is off in the power state gives no level.
A jumper counts as open unless its symbol says that it is closed, and a note names it.

Flip-flops, registers and counters are out: their outputs depend on what was before.

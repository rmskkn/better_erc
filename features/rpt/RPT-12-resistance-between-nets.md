---
id: RPT-12
title: Resistance between nets
status: wip
summary: Resistance between two nets through connectors, resistors, FETs, switches, zeners.
code:
  - erc_calc/src/resistance.rs
  - erc_calc/tests/it/resistance.rs
---

The inputs `from` and `to` name the nets. The figure counts every way that conducts, not only the shortest, with the ends of the tolerances. MOSFETs, switches and jumpers on the lowest way count as on. A part of unknown resistance makes the figure unknown, unless it hardly matters.

A diode, a Zener diode or a bipolar transistor has no resistance that one number gives: the notes name it.

The low end of a MOSFET or a winding is 0 Ω where no source states a lowest value: a datasheet gives the typical or the highest one.

Missing: elements of one part in parallel (a resistor array or a dual MOSFET is unknown there with the reason, windings and contacts count as one), the contact resistance of mated connectors, the resistance of fuses and analog switches (part files have no figure for them), the on-resistance at the gate voltage of the board, and the ways through relays, load switches and potentiometers.

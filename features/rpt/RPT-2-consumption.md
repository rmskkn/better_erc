---
id: RPT-2
title: Consumption
status: wip
summary: Quiescent or consumption current for a chosen power state.
code:
  - erc_calc/src/consumption.rs
  - erc_calc/tests/it/consumption.rs
---

For each supply that is on, a table lists what takes its current: resistors between supplies and grounds, LEDs, converters with the load on their output, and backup pins. What an LED or pull-up adds while a pin or switch turns it on is a table of its own. A current that the project file states for a net counts in place of the parts on it. `berc calc --only consumption` and the Calculations page show them.

A net is a supply when a converter, connector or battery feeds it and an IC or module takes its supply from it. Supplies where no current is known get no entry; one note names them together, and another names the supply nets that nothing is seen to feed. Where several supplies feed one load, its current is unknown on each. A connector on a rail that the board makes is named, as what it feeds does not count.

Missing: the supply current of ICs and converters. The part data has no figure for it, in run or in sleep, so it is unknown unless the project file states the current of the net or the input `ic` gives one for all.

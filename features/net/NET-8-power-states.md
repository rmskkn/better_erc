---
id: NET-8
title: Power states
status: wip
summary: "Power states: which rails are on in each state, which parts are powered."
code:
  - erc_analysis/src/power_states.rs
  - erc_analysis/src/power_states
  - erc_checks/src/project_file/power_states.rs
---

The project file's `[power_states.NAME]` is read: the rails that are off and the voltages that differ.

Missing: an analysis that uses `[power_states]` (until then it gives a warning), its page in the docs, `--state`, a rail's voltage per state, the levels of nets, a lost VBIAS, an MCU that loses its own supply.

---
id: NET-8
title: Power states
status: wip
summary: "Power states: which rails are on in each state, which parts are powered."
code:
  - erc_analysis/src/power_states.rs
  - erc_analysis/src/power_states
  - erc_checks/src/project_file/power_states.rs
  - better_erc_app/src/panels/power_state.rs
  - better_erc_app/src/panels/power_state/edit.rs
---

A state read from the schematic is a switch that is off, a source that is absent, or one source alone. A regulator that lost its bias supply is off in it. A part whose supplies are all off drives no enable: the pulls on the line decide, and without a pull the rail is unknown.

`[power_states.NAME]` of the project file adds a state: the rails that are off, and the voltages that differ. A rail fed only from rails that are off is off too. A link or a diode passes on that its rail is on, and a link its voltage. Every other rail is unknown in the state. The calculations and the views use the voltages of the chosen state.

The picker in the top bar chooses a state. Its dialog names, changes and removes a state of the project file.

Missing: its page in the docs, `--state` for commands other than `berc calc`, the levels of nets.

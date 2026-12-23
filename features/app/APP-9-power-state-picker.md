---
id: APP-9
title: Power state picker
status: done
summary: "The power state of each project, picked in the top bar, applies to every view."
code:
  - better_erc_app/src/panels/power_state.rs
related: [NET-5]
---

The first state is everything on. The others are the ones the power structure knows: a rail switched off, a source or a
plug out. The hover of a state names what is off, absent or may be off in it. The picked state opens again with the
project.

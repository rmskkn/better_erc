---
id: TOOL-6
title: Library facade
status: wip
summary: Library facade crate `better_erc` that berc and the app depend on alone.
code:
  - better_erc/src/lib.rs
  - better_erc/src/workspace/mod.rs
  - better_erc/src/workspace/query/mod.rs
---

`workspace::Workspace` is a session with several open projects: each has a whole `Snapshot` (boards, links, check run,
analyses), loaded on worker threads and again when its files change. `Selection` answers the views with plain data:
findings, nets, parts, link pin tables, the power graph per state and I2C buses. `ItemRef` names an item as text.

Missing: writes to the project file (waivers, answers), schematic drawing queries. Fonts and footprint libraries
are not watched.

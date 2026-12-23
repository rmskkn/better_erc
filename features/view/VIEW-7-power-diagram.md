---
id: VIEW-7
title: Power diagram
status: wip
summary: "Power diagram: sources, converters, switches, rails and loads across linked boards, with backfeed paths and SVG export."
code:
  - better_erc_app/src/views/power/mod.rs
  - better_erc_app/src/views/power/query.rs
  - better_erc_app/src/views/power/diagram.rs
  - better_erc_app/src/views/power/backfeed.rs
  - better_erc_app/src/views/power/list.rs
related: [VIEW-14]
---

Up to 12 rails each node shows its values; above that nodes start folded to one line with the voltage and stand closer. A
click on a rail in the list brings its node up to reading size.

Missing: the path of a backfeed as data. The view works it out from the finding's subjects, which do not say which rail
feeds which.

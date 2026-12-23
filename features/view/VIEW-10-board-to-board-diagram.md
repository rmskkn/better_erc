---
id: VIEW-10
title: Board-to-board diagram
status: wip
summary: "Boards view: the linked boards with their connectors, each link with the pins that meet, their nets and what clashes."
code:
  - better_erc_app/src/views/boards/mod.rs
  - better_erc_app/src/views/boards/query.rs
  - better_erc_app/src/views/boards/diagram.rs
  - better_erc_app/src/views/boards/pins.rs
related:
  - VIEW-11
---

A link that clashes has a sign: red when it clashes however it is plugged, amber when only one way does. A click on a
link shows its pins and selects both connectors; a connector selected in another view opens its link. The needles of a
fixture on one board are one link.

Missing: a filter of the pins; a link between two open projects.

---
id: RPT-29
title: Consequences under their cause
status: done
summary: "A finding that follows from another check's finding is shown under it, and raises its severity."
code:
  - erc_checks/src/cause.rs
  - erc_checks/src/engine.rs
  - better_erc_app/src/views/findings/block.rs
related: [RPT-28, RAIL-3, RAIL-9, WIRE-5, SHORT-6, MUX-4, BOOT-6, IO-13]
---

The app's Findings view lists what a finding leads to under it and does not count it. Its filters judge the cause, and
the text filter looks in both. The open finding links to its cause and its consequences.

---
id: DBG-19
title: Debug header VTref not wired straight to the target rail; a header VCC pin that back-powers the board
status: done
summary: Debug header VTref not wired to the target rail, or a header supply pin that back-powers the board.
code:
  - erc_checks/src/dbg/dbg_19.rs
---

A series resistor of up to `series_resistor_min` (100 Ω) in VTref is accepted.

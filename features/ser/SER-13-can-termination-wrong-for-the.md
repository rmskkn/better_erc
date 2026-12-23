---
id: SER-13
title: CAN termination wrong for the node's place
status: done
summary: CAN termination wrong for the node's place.
code:
  - erc_checks/src/ser/ser_13.rs
---

On a bus that leaves the board, a single 60 Ω is a suggestion, and so is a fixed 120 Ω while the project does not state
the place (`bus_end`). Both are right on a bus that stays on the board.

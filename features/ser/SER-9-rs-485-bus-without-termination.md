---
id: SER-9
title: RS-485 bus without termination at both ends
status: done
summary: RS-485 bus without termination at both ends.
code:
  - erc_checks/src/ser/ser_9.rs
---

On a bus that leaves the board, a single 60 Ω is a suggestion, and so is a fixed 120 Ω while the project does not state
the place (`bus_end`).
A fixed termination with `bus_end = false` is a warning.

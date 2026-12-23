---
id: NET-28
title: Interface recogniser
status: planned
summary: "Interfaces such as SPI, UART, CAN and USB recognised from pin functions and the circuit, not only from the names of nets."
code:
  - erc_analysis/src/buses/mod.rs
  - erc_analysis/src/buses/recognise.rs
related: [VIEW-12, NET-12, NET-22]
---

The types of an interface, its lines and what told each are there, and the snapshot of a design keeps the result.

Missing: the recogniser, which finds nothing yet; the Buses view on it.

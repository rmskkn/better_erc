---
id: VIEW-12
title: Interface list
status: wip
summary: "Buses view, Other interfaces page: SPI, UART, CAN, USB, SWD and more, each with its parts, nets and what told it."
code:
  - better_erc_app/src/views/buses/interfaces.rs
  - better_erc_app/src/views/buses/list.rs
related: [VIEW-8]
---

The names of nets and pins tell the interface; NET-28 will recognise them from the circuit.

Missing: interfaces on pins that are named by port only (`PA13`, NET-12); kinds without a name table; interfaces that
cross a buffer as one.

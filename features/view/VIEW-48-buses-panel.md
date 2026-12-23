---
id: VIEW-48
title: Buses panel
status: done
summary: "Panel of the Buses page: the I2C buses by name and the other interfaces by kind."
code:
  - better_erc_app/src/views/buses/panel.rs
related: [VIEW-44, VIEW-8, VIEW-12]
---

The number at a bus is that of the parts on it, without its pull-ups. The number at a kind is that of its interfaces; only
kinds the design has are listed. Buses of the same name on several boards have the board's name before it.

A design without an I2C bus or without another interface says so. The group the page is filtered by stays in the panel
when a reload removes its bus or its last interface.

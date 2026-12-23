---
id: VIEW-8
title: I2C device map
status: wip
summary: "Buses view, I2C page: a diagram of one bus tree and a table of all buses, with addresses, pull-ups, multiplexers and linked boards."
code:
  - better_erc_app/src/views/buses/mod.rs
  - better_erc_app/src/views/buses/query.rs
  - better_erc_app/src/views/buses/diagram.rs
  - better_erc_app/src/views/buses/table.rs
related: [NET-4, VIEW-12]
---

A tree is a bus and all it reaches through multiplexers, translators and parts in series. Devices of one address, as
I2C-5 and I2C-15 find them, have a sign. An address that open straps leave open shows as each possible one.

Missing: whether a multiplexer's channel is switched on; parts beyond a translator whose other side has no SCL and SDA
names; sorting by a column.

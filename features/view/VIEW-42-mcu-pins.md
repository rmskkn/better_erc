---
id: VIEW-42
title: MCU pins view
status: wip
summary: "MCU pins view: each controller's pins with function, levels before firmware, pulls and far ends, conflicts first."
code:
  - better_erc_app/src/views/mcu/mod.rs
  - better_erc_app/src/views/mcu/query.rs
  - better_erc_app/src/views/mcu/circuit.rs
  - better_erc_app/src/views/mcu/rom.rs
  - better_erc_app/src/views/mcu/table.rs
related: [VIEW-1, RPT-13]
---

One controller shows at a time. The conflicts are the findings of `BOOT-*`, `MUX-*` and `IO-9`; a pin with one stands
in the first group of the table. A function that only names tell has a `?`. What neither the design nor the part data
tells is a dash with the reason on hover.

Missing: the level at reset where the part data states none for the pin; the ROM bootloader's chip selects; the query
in `better_erc::workspace`, so that the CLI can answer the same (the view works the pins out in its own query).

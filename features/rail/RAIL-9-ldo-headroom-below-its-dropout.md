---
id: RAIL-9
title: LDO headroom below its dropout at load
status: done
summary: LDO headroom below its dropout at load.
code:
  - erc_checks/src/rail/rail_9.rs
---

The lowest VBUS is 4.75 V for USB Type-C (`usb_c_vbus_min`) and 4.40 V for older or unknown connectors (`usb_vbus_min`).

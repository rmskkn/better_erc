---
id: RAIL-25
title: Input range below the regulator's minimum Vin or UVLO
status: done
summary: Input range below the regulator's minimum Vin or UVLO.
code:
  - erc_checks/src/rail/rail_25.rs
---

The lowest VBUS is 4.75 V for USB Type-C (`usb_c_vbus_min`) and 4.40 V for older or unknown connectors (`usb_vbus_min`).

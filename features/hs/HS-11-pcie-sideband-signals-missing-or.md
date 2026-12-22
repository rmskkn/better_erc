---
id: HS-11
title: PCIe sideband signals missing or unpulled
status: wip
summary: PCIe sideband signals missing, without a pull-up, or a card without its presence loop.
code:
  - erc_checks/src/hs/hs_11.rs
---

Missing: WAKE# and CLKREQ# not connected at all; pull-ups on lines that an MCU, SoC or undescribed IC reads.

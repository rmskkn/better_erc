---
id: SER-18
title: SPI chip select shared, or a MISO that does not tri-state
status: wip
summary: SPI chip select shared by two slaves, or a slave whose MISO does not tri-state on a shared MISO.
code:
  - erc_checks/src/ser/ser_18.rs
---

Missing: slaves other than logic outputs that hold MISO when deselected; no part data states it.

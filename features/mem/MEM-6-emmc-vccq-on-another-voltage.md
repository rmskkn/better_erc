---
id: MEM-6
title: eMMC VCCQ on another voltage than the host IO bank, or RST_n without a pull-up
status: wip
summary: eMMC VCCQ on another voltage than the host's IO bank, or RST_n without a pull-up.
code:
  - erc_checks/src/mem/mem_6.rs
---

Missing: hosts whose IO supply is unknown; an RST_n driven by a host pin without a pull.

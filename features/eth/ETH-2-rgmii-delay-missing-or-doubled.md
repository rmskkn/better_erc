---
id: ETH-2
title: RGMII delay missing or doubled
status: wip
summary: RGMII delay missing or doubled.
code:
  - erc_checks/src/eth/eth_2.rs
  - erc_checks/src/project_file/rgmii.rs
---

Missing: the length of the clock trace; only the DP83867 and KSZ9031 have delay data.

---
id: TEST-6
title: Clock, reset or enable net without a test point
status: done
summary: Clock, reset or enable net without a test point.
code:
  - erc_checks/src/test/test_6.rs
---

Fast clocks and RF lines are not skipped; a solder mask opening over the trace is enough. A reset button is no test point.

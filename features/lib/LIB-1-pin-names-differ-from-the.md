---
id: LIB-1
title: Pin names differ from the same part elsewhere
status: wip
summary: Symbol pin names differ from the same part elsewhere in the database.
code:
  - erc_checks/src/lib/lib_1.rs
---

Missing: part data holds pin names without numbers, so parts other than MCUs are compared only within the design.

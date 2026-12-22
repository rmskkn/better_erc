---
id: TOOL-28
title: Compare two berc versions
status: done
summary: "`berc checks compare --against BERC`: findings gone and added per design and check between two berc versions ([docs/development.md](docs/development.md))."
code:
  - better_erc/src/diff/findings.rs
  - berc/src/compare.rs
related: [RPT-23]
---

Findings match by board and fingerprint. Candidates of the judgement checks are not compared.

---
id: RPT-28
title: Similar findings as one block
status: done
summary: "Findings of one check that say the same are one block in text, Markdown and the app, every one named."
code:
  - erc_checks/src/report/alike.rs
  - erc_checks/src/report/list.rs
  - better_erc/src/workspace/query/findings.rs
  - better_erc_app/src/views/findings/block.rs
related: [RPT-27, RPT-29]
---

The app's Findings view draws the blocks of `arrange` within each of its groups. A click on a member opens it.

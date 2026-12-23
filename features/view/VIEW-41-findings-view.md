---
id: VIEW-41
title: Findings view
status: wip
summary: "Findings view: grouped, filtered findings; the open one shows its fix, items, figures with sources and the check's page."
code:
  - better_erc_app/src/views/findings/mod.rs
  - better_erc_app/src/views/findings/query.rs
  - better_erc_app/src/views/findings/order.rs
related: [VIEW-1, APP-8, RPT-28, RPT-29]
---

Groups by check, severity, item or board, and they fold. Filters: text, severity, confidence, waived. A click on a
finding opens it and selects its items in every view; a click on a name selects that item. "Copy as text" gives the
whole finding. A project whose checks could not run is named on top with the reason; the toolbar
says which project its counts leave out, and has dashes in place of counts when no project could be checked.

Missing: writing a waiver (the button is off until then, CFG-3), a baseline to compare with.

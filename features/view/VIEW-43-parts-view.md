---
id: VIEW-43
title: Parts view
status: done
summary: "Parts view: every part with its findings, class, value, order code, footprint, sheet, supply and whether it is fitted, filtered and in any order."
code:
  - better_erc_app/src/draw/part_icon.rs
  - better_erc_app/src/views/parts/mod.rs
  - better_erc_app/src/views/parts/query.rs
  - better_erc_app/src/views/parts/table.rs
related: [VIEW-1, APP-8]
---

A click on a column's title orders the rows by it, a second click turns the order round. A part that lacks the value
stays last both ways. The page's panel (VIEW-44) leaves the parts of a type, those with findings or those not fitted.

Missing: a part with several order codes shows the first; the inspector shows all.

Each part has the icon of its type: 70 icons in `better_erc_app/icons/parts`, one style, drawn in the text colours.

---
id: VIEW-50
title: Compare page
status: done
summary: "Two revisions of a design compared: the changed nets, parts and BOM lines, grouped."
code:
  - better_erc_app/src/views/compare
  - better_erc/src/diff/revision.rs
related: [VIEW-44]
---

The open design is compared with another one, a file or a folder, or with a git revision of itself. The choice is kept
with the project's tab.

A copy of the view follows the project in front or shows one of its own. A text typed in the revision field counts only
while the page is in front.

The page lists one row for each net, part and BOM line that is not the same in both: its name, how it changed, what only
the older revision has and what only the open design has. The rows stand under *Nets*, *Parts* and *BOM lines*, which
fold; the panel has the same groups with their counts. A net with other pins and the same name is one row with the pins
that are gone and those that are new. A click on a net or part selects it in every view; what the open design does not
have says so on hover.

A revision that cannot be read shows its reason, and the counts of the panel are not known then. Only the project's own
board is compared, not the boards linked to it. *Read again* notices a branch that moved or an older file that changed:
the app watches only the open design.

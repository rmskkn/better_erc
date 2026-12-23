---
id: VIEW-17
title: Pedantic review mode
status: wip
summary: "Pedantic review mode: each net with its interface, approve or reject, comments by audience."
code:
  - better_erc/src/review.rs
  - better_erc_app/src/views/review
related: [VIEW-44, APP-10]
---

A verdict on a net or part is approved, rejected or a comment, with a text and whom it is for. The verdicts are kept in
`<name>.review.toml` beside the project file, by item name, and can be committed. Each has a hash of what it was given
on: the pins of a net, or the value of a part and the net of each of its pins. A net or part with another hash has lost
its verdict. A verdict is written and read again without a check run.

Only the project's own boards have verdicts: a linked board has a review file of its own.

Missing: the page (it says that it is not there yet), the groups of its panel, verdicts from `berc`.

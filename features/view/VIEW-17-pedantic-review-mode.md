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

The page has the list of the nets or the parts and, beside it, the open one: its verdict, the text and whom it is for,
its interfaces with their pull-ups or termination, its findings and its pins. The findings about it are counted as in
the list, each with what it leads to beneath; those that only name it are apart, under "Also named in". Approve and reject go on to the next item
to review once the file is written; a verdict that the file refuses leaves the item open with its text. No other verdict
can be given until the file is written or refuses it. The page's panel has four groups of nets and parts together: to
review, changed since, approved, rejected. An item with a comment only is still to review. When a review file cannot be
used, the verdicts and the counts are not known, and the page says why.

Missing: verdicts from `berc`.

---
id: APP-8
title: Shared selection and hover
status: wip
summary: "One selection and one hover for all views: a name lights the same item everywhere, and a click selects it."
code:
  - better_erc_app/src/session/focus.rs
  - better_erc_app/src/draw/name.rs
  - better_erc_app/src/panels/inspector/mod.rs
---

A net stands for its members on every board it runs over. The answers of the views' queries are kept until the boards
or the power state change (`better_erc_app/src/session/answers.rs`).

The right panel shows what is selected, and where each value comes from:

- a part: class, value, order codes, footprint, sheet, supply, rails, pins, findings and fields
- a net: its voltage with everything that states it, supply with the reason, the boards it runs over, pins, findings
- a pin: its part, function, net, voltage and supply
- a board: what it was read from, and how much is on it
- several items: a list to pick one from

What a finding leads to is under it and not counted. Findings that only name the item are apart, under "Also named in".

Missing: a part's ratings, and what a pin can do.

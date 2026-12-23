---
id: APP-8
title: Shared selection and hover
status: wip
summary: "One selection and one hover for all views: a name lights the same item everywhere, and a click selects it."
code:
  - better_erc_app/src/session/focus.rs
  - better_erc_app/src/draw/name.rs
  - better_erc_app/src/panels/inspector.rs
---

A net stands for its members on every board it runs over. The answers of the views' queries are kept until the boards
or the power state change (`better_erc_app/src/session/answers.rs`).

The right panel shows what is selected: a net's voltage, supply and pins, a part's data and pins, a pin, and the
findings about each, with what a value comes from.

Missing: a part's fields and ratings, and what a pin can do, in the inspector.

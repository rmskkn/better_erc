---
id: APP-8
title: Shared selection and hover
status: wip
summary: "One selection and one hover for all views: a name lights the same item everywhere, and a click selects it."
code:
  - better_erc_app/src/session/focus.rs
  - better_erc_app/src/draw/name.rs
---

A net stands for its members on every board it runs over. The answers of the views' queries are kept until the boards
or the power state change (`better_erc_app/src/session/answers.rs`).

Missing: the inspector.

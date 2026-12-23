---
id: VIEW-52
title: Calculations view
status: done
summary: "Calculations page: the circuits that each calculation finds, with their figures, tables, curves, notes and inputs ([docs/calculations.md](docs/calculations.md))."
code:
  - better_erc_app/src/views/calc/mod.rs
  - better_erc_app/src/views/calc/query.rs
  - better_erc_app/src/views/calc/list.rs
  - better_erc_app/src/views/calc/detail.rs
  - better_erc_app/src/views/calc/curve.rs
  - better_erc_app/src/views/calc/inputs.rs
  - better_erc/src/workspace/query/calc.rs
related: [RPT-6, TOOL-29]
---

The view knows no calculation: a new one in `erc_calc` shows without a change here. A click on an entry selects its
parts and nets in every view. The inputs are not saved with the layout, because they name parts and nets of one design.

The entries of a calculation without a known figure are a closed group under the others, with their number and the data
that most of them lack. A click opens it. The filter finds them in any case.

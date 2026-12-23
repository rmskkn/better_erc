---
id: TOOL-29
title: Calculations on the command line
status: done
summary: "`berc calc`: what the circuits of a design do in figures with tolerances and sources, as text, JSON or Markdown ([docs/calculations.md](docs/calculations.md))."
code:
  - better_erc/src/calc/mod.rs
  - better_erc/src/calc/text.rs
  - better_erc/src/calc/markdown.rs
  - berc/src/calc.rs
related: [RPT-6, VIEW-52]
---

Each calculation of `erc_calc` finds its circuits itself. `--only`, `--part` and `--net` choose the circuits, `--state`
the power state, `--set` gives a calculation its inputs, and `--list` names the calculations.

---
id: VIEW-6
title: Signal tracing
status: wip
summary: "Signal trace: the selected net or pin followed through series parts, switches, translators and connectors to its ends, across linked boards."
code:
  - better_erc_app/src/views/trace/mod.rs
  - better_erc_app/src/views/trace/follow.rs
related: [NET-10]
---

Every net shows what hangs at it (pulls, dividers, capacitors, clamps), every end its pin, direction and supply. A trace
stops after a set number of parts on one way or 40 nets, says where, and goes on from there with a click.

Missing: the workspace's analyses keep no conduction graph, so each trace works it out again, without the project's own
part files and `parts.lock.toml`; a side part cannot be selected on its own; the position of a switch or mux is not known.

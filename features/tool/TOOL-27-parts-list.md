---
id: TOOL-27
title: Parts list
status: done
summary: "`berc parts list`: every part of one or more designs with symbol, class, MPNs and footprint, as JSON with each pin's net, type, use and no-connect flag ([docs/net-lookup.md](docs/net-lookup.md))."
code:
  - better_erc/src/lookup/list.rs
  - berc/src/lookup.rs
related: [TOOL-26]
---

Each part has the shape `berc part --json` gives. A design is read once; several are read at a time (`--jobs`).

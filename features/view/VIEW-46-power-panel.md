---
id: VIEW-46
title: Power panel
status: done
summary: "Panel of the Power page: the rails with voltage and state; a click selects one and scrolls to it."
code:
  - better_erc_app/src/views/power/panel.rs
related: [VIEW-44, VIEW-7]
---

Each circuit has a heading with the number of its rails that are on in the chosen power state. A row shows the rail's
name, its nominal voltage and `on` or `off`. A voltage or state that is not known is a dash, with the reason on hover.

A click selects the rail in the diagram and brings it into sight; the other rails stay. A second click lets go of it. A
rail that the design lost keeps its row until it is let go. A rail that runs over linked boards is one row.

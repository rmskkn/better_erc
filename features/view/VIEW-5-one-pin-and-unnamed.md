---
id: VIEW-5
title: One-pin and unnamed nets
status: done
summary: "Panel of the Nets page: the nets by class, the rails, the one-pin nets and the unnamed ones, click to see where they go."
code:
  - better_erc_app/src/views/nets/panel.rs
related: [VIEW-44, VIEW-1]
---

The groups are *Rails and grounds*, *One pin*, *Unnamed*, and one for each net class, each with its number of nets. A
click filters every view of the page, a second click shows every net again.

One pin counts over linked boards: a net that goes on to another board is not one of them. Unnamed nets are those that no
label and no power symbol names, unconnected pins among them. Nets whose class the design does not state (some
imported netlists) are a group of their own, *No class stated*.

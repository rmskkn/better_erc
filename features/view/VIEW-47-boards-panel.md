---
id: VIEW-47
title: Boards panel
status: done
summary: "Panel of the Boards page: the boards with the number of their links; a click shows the links of one."
code:
  - better_erc_app/src/views/boards/panel.rs
  - better_erc_app/src/views/boards/link.rs
related: [VIEW-44, VIEW-10, APP-10]
---

A row is a board in scope or one at the far end of a link, with the number of its links; the hover names the connectors
of each. With several projects in scope each has a heading. The needles of one board on another count as one link.

The number is a dash while a connector names one of a linked board and the two could not be linked; the hover says which.

A click shows the board with those it is linked to, a second click shows all again. A board without links takes a click
too. A board that the design lost keeps its row until it is let go.

Below the rows is the form that links the project in front to another open project (APP-10).

---
id: VIEW-49
title: MCU pins panel
status: done
summary: "Panel of the MCU pins page: the controllers with the number of their conflicts."
code:
  - better_erc_app/src/views/mcu/panel.rs
related: [VIEW-44, VIEW-42]
---

A click on a controller shows its pins, also when it has no conflicts; a second click goes back to the first one. With
several projects in scope the controllers are listed under their project.

Where the checks did not run the number is a dash, and the reason is in the hover text.

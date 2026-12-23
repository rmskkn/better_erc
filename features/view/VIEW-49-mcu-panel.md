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

When the page's controller is gone from the boards in scope, the view says so and offers to clear the filter: it never
shows the pins of another one.

The number is a dash, with the reason on hover, when no conflict was found and not every check could look: the checks
did not run, the vendor pin data does not have the part, or a check lacks data of the design. A check that only waits
for a project setting does not count. When some conflicts were found, the hover text says that there may be more.

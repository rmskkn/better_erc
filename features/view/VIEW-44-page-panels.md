---
id: VIEW-44
title: Page panels and filters
status: done
summary: "The left panel is a rail of page icons with the groups of the page beside it; a click on a group filters every view of the page."
code:
  - better_erc_app/src/draw/group.rs
  - better_erc_app/src/pages.rs
  - better_erc_app/src/session/page_filters.rs
  - better_erc_app/src/views/parts/panel.rs
related: [APP-2, VIEW-43]
---

A group has an icon, a name and a count. A second click on it shows everything again. The filter belongs to the page and
the project: each view shows it in its toolbar as a chip that clears it, and it is saved with the project's tab.

The Parts page has the groups *With findings*, *Not fitted* and one for each type of part.

*Page names* at the top of a panel shows the pages with their names in its place; *Ctrl+B* or *View > Page panel* brings
the panel back. A page without a panel (Trace) shows the names.

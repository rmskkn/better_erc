---
id: APP-2
title: Pages, project tabs and status bar
status: done
summary: "The views as pages in the left panel, the open projects as tabs in the top bar. Load and check progress as jobs, failures as messages in the status bar."
code:
  - better_erc_app/src/pages.rs
  - better_erc_app/src/panels/projects.rs
  - better_erc_app/src/session/bridge.rs
---

Each page starts with its view and keeps tiles of its own, so other views can stand beside it. The View menu and
*Ctrl+1* to *Ctrl+8* show the pages. A page's own panel stands beside the
icons of the pages (VIEW-44). The light at *Findings* is that of the worst finding.

The views show the project of the tab in front with the boards linked to it. A tab says when its project is loading,
being checked or did not load; its menu reloads the project. A view's scope picker shows all projects or one board
instead.

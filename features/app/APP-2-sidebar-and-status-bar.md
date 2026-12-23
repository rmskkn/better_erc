---
id: APP-2
title: Workspace panel and status bar
status: done
summary: "The open projects with their boards, links and findings in the left panel. Load and check progress as jobs, failures as messages in the status bar."
code:
  - better_erc_app/src/panels/workspace.rs
  - better_erc_app/src/session/bridge.rs
---

A project's light has a word beside it: loading, checking, did not load, not checked, or its findings by severity. A
click on *All projects*, a project or a board sets the scope of every view that has none of its own. The menu of a
project reloads and closes it.

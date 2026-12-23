---
id: APP-10
title: Edits from the app
status: done
summary: "The project file changed from the app: net voltages, waivers, power states and links between open projects."
code:
  - better_erc_app/src/session/edit.rs
  - better_erc_app/src/panels/inspector/net.rs
  - better_erc_app/src/panels/power_state
  - better_erc_app/src/views/findings/waive.rs
  - better_erc_app/src/views/boards/link.rs
related: [CFG-12, CFG-3, NET-8]
---

Each edit is written to the project file with its comments and order kept, and the project is read again. A refused edit
is a message with its reason. When the file changed on the disk since it was read, nothing is written.

- The inspector of a net sets the voltage the project file states.
- A finding is waived, and a waiver removed (`CFG-3`).
- The list of power states names, changes and removes a state (`NET-8`).
- The panel of the Boards page links a connector to one of another open project (`VIEW-47`).

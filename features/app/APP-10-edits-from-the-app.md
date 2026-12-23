---
id: APP-10
title: Edits from the app
status: wip
summary: "The project file changed from the app: the voltage of a net in the inspector."
code:
  - better_erc_app/src/session/edit.rs
  - better_erc_app/src/panels/inspector/net.rs
related: [CFG-12, CFG-3, NET-8]
---

The inspector of a net has the voltage the project file states. A new one is written to the file, and the project is
read again. A refused edit is a message with its reason.

Missing: a waiver from a finding, power states, a link to another open project.

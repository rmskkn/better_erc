---
id: VIEW-45
title: Findings panel
status: done
summary: "Panel of the Findings page: the findings by severity, check and sheet."
code:
  - better_erc_app/src/views/findings/panel.rs
related: [VIEW-44, VIEW-41, RPT-29]
---

Every severity has a group, and each check and each sheet with a finding. A finding about several sheets counts on each.
Sheets with the same path on several boards have the board's name before it.

Waived findings are not counted: the view hides them at first, and a line under the groups says how many there are. When
a project of the scope could not be checked, no count is known: a line says why, and so does the hover of a count.

A finding that stands under its cause is not counted. When the cause is waived, it counts on its own again.

The group the page is filtered by stays in the panel when a reload leaves it without a finding.

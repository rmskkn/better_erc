---
id: CFG-12
title: Project file writer
status: done
summary: "One writer of the project file that keeps comments, order and formatting: waivers, net voltages, power states, links."
code:
  - erc_checks/src/project_file/edit.rs
  - erc_checks/src/project_file/fs.rs
related: [CFG-2, CFG-3, APP-10]
---

Edits are done all together or not at all, and the file is replaced in one step. An edit is refused with the reason when
the file changed since it was read, when a table has a form the edit cannot change, or when the result would not read.
A design without a project file gets `<name>.berc.toml`. `berc waive` writes through it.

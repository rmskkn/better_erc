---
id: APP-1
title: App window
status: done
summary: "Desktop app on the `ve_app` shell of vhrd_egui: bars, side panels, tiles of views, settings, about and debug windows."
code:
  - better_erc_app/src/app.rs
---

`better_erc PATH...` opens designs. The open projects, with their names and power states, open again at the next
start. *File* opens files, a folder, or one design from several netlist files, reloads and closes. The state of a start
that died before its first frame is moved aside. The app draws without vsync on Wayland, so a window on a hidden
workspace never blocks. Closing takes the window back from
every thread first, so a load or a query under way frees nothing of it.

The open dialog names the files it takes: KiCad projects first, then schematics and boards, then netlists. A
`board.berc.toml`, `berc.toml`, `.kicad_prl` or `.kicad_dru` opens the design it belongs to, in `berc` as well.

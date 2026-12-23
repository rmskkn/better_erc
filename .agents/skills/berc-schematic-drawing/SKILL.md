---
name: berc-schematic-drawing
description: Use when drawing, editing or tidying a KiCad schematic sheet to better_erc's style, fixing DRAW or WIRE findings, or moving overlapping symbol fields with `berc place-fields`.
---
# Drawing schematics the better_erc way

Full rules with reasons: `docs/drawing-guide.md`; KiCad commands per rule: `docs/kicad-tips.md`. `DRAW` checks measure most rules, `WIRE` checks cover connectivity hygiene. Defaults below = settings project can change under `[drawing]` in project file or with `--set`.

## Before you edit a schematic file

- Close sheet in KiCad, or make sure no `~NAME.kicad_sch.lck` / `~NAME.kicad_pro.lck` exists. KiCad's next save overwrites edit made while it holds file; berc's writing commands refuse to write then.
- Check result with `berc check PATH --only DRAW,WIRE`. DRAW findings judged on every sheet of real design; in this repo's test suite compared only on `draw-*` test schematics.

## The rules in short

Sheet:
- One function per sheet, named by function (`USB-C input`), file named after it. More than 3 or 4 sheets: start with index sheet.
- A4 or A3 landscape, one size per project; circuit centred, filling about half sheet.
- Title block on every sheet, `${REVISION}` set once for project.

Sections:
- Group parts by function into sections at least `drawing.section_gap` (10 mm) apart, more than gaps inside section.
- 2.54 mm bold free-text heading above each section's top-left corner; key numbers in 1.27 mm parameter box under it. Side-by-side sections share heading row; stacked ones share left edge.

Flow and orientation:
- Signals and power flow left to right, power from high to low voltage. Connectors at sheet edge, their protection between them and rest.
- Keep library orientation of multi-pin parts. Sheet pins: inputs left, outputs right, power on top.
- Ground symbols point down below their pin, positive supplies up, negative supplies down.

Power nets:
- Name rails `+<voltage>_<source or group>` with `V` as decimal point: `+3V3_LDO`, `+5V_USB`, `-5V_CP`, `+VIO_ADJ`. Avoid `VCC`, `V3V3`, `3.3V_A`. Plain `+3V3` fine with one 3.3 V rail. One ground, `GND`; `GND_<group>` only behind an isolation barrier, `AGND` only as local ground of a single regulator (`GND-1`).
- One power or ground symbol per pin group of part, joined with short stubs. Decoupling capacitor always keeps own symbol.
- In section, all ground symbols on one row, all supply symbols on another; input labels in left column, outputs in right column.
- Decoupling capacitors vertical (rail up, ground down), beside pin they serve, in pin order.
- Colour rails through net classes (`Power` with `+*` and `*/+*`, `Ground` with `GND`), not symbol by symbol.

Wires and labels:
- Everything that connects on 1.27 mm grid. 90° wires only. No 4-way junctions (two staggered T's with dots). Avoid crossings.
- No wire through body, label or text. Never pin on pin: at least 1.27 mm wire between pins.
- Wire leaves pin straight for at least `drawing.pin_lead` (1.27 mm) before bending. Exception: test points.
- Wires inside section, labels between sections. Narrowest label scope that works: local, then hierarchical, global only for nets that are everywhere.
- Label lies on horizontal stub at least its text plus one grid step long. Left side: label at stub's left end, left-justified. Right side: right end, right-justified. In KiCad 10 side comes from justification, not angle.
- Group of signals that each reach 3+ places = bus (`D[0..7]`, `{SDA SCL}`), every entry labelled.

Text:
- Reference and value on every part, horizontal, beside body. Nothing below 1.27 mm. Sentences start with capital letter unless they start with net, part, unit or code.
- No text over text, body or wire. Clearance margins (defaults): part body 1.27 mm, power symbol 1.27 mm, text 0.635 mm, packed parts 0.127 mm with `drawing.clearance.spacing = "tight"` (default) or full margins with `"sparse"`.
- Items near each other share row or column exactly. Offset under `drawing.align.snap` (5.08 mm) = near miss to fix.

Notes:
- No loose text except section headings. Each note = text box of a kind with bold 1.27 mm heading: TODO, Information, Caution, Debug, Critical, Layout, Cost, Ref. `Kind:` prefix (`Debug: J3 shorts the boot pin`) also sets kind; cost line or `See N4` needs none.
- Note box = lead line plus numbered or bulleted items of at most `drawing.note.item_words` (15) words; tables go in KiCad table.
- Note about part draws dotted purple leader to it, `rgb(142, 92, 205)`, ending 0.635 mm before small part's outline.
- Kind colours come from legend sheet if project has one, else `drawing.note.colour.<kind>`, else defaults in guide.

Parts:
- No-connect flags only where datasheet allows. DNP is the attribute, never value text.
- Place every unit of multi-unit part, including power unit.
- Simulation-only parts: own symbols, `in_bom no`, `on_board yes`, grouped at section edge.

Routing trade-offs scored (length 1 per grid step, bend 2, crossing 4 or 8 near pin, extra power symbol 6, detour 4); DRAW-40 reports tie when redraw saves at least `drawing.route.min_saving` (2).

## Move overlapping fields: berc place-fields

```sh
berc place-fields hw/board                 # dry run: per symbol the layout it chose, DRAW-9/DRAW-34 counts before -> after
berc place-fields hw/board --write         # edit the .kicad_sch files (KiCad closed)
berc place-fields hw/board --sheet "USB-C input" --set drawing.clearance.spacing=sparse
```

Only moves fields that overlap something, crowd neighbour, sit more than `drawing.fields.gap_max` (2 mm) away, or form off-style column. Bodies, wires, labels and notes never move. Clears `fields_autoplaced` on moved symbols so KiCad keeps placement. Second run finds nothing to do.

Hides only rating at its board default (`DEFAULT_R_PACKAGE`, `DEFAULT_R_POWER`, `DEFAULT_C_PACKAGE`, `DEFAULT_C_DIELECTRIC`, `DEFAULT_C_VOLTAGE` text variables). `drawing.fields.hide_defaults = "always"` hides every default rating first. Field style settings (`pitch` 2 mm, `body_gap` 0.635 mm, `step` 0.25 mm, `ends_raise` 1.27 mm) in `docs/place-fields.md`.

## Where to read more

- `docs/drawing-guide.md`: every rule, colour set that passes DRAW-42, note box geometry, routing weights
- `docs/checks/draw/index.md`: every `drawing.*` setting with default
- `docs/place-fields.md`, `docs/kicad-tips.md`

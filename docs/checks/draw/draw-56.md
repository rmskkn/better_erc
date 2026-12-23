# `DRAW-56` Net in pieces where a wire would do

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | hard, depends on NET-26 |

**Data it needs:** drawing geometry, part classes. **Folds in:** [`DRAW-52`](draw-52.md), [`DRAW-54`](draw-54.md).

<!-- berc:facts-end -->

**Looks at.** Part classes, the schematic drawing (geometry).

**What it catches.** A small part, or a few parts wired only to each other, joined by a label to another piece of its net on the same sheet, where a wire would do: a pull-up drawn apart from the IC pin it serves, a protection diode beside its connector but tied to it by a label, a capacitor from a rail to ground drawn alone instead of wired to the supply pin it decouples.

**Why it matters.** A reader follows wires. Two pieces of one net joined by a name ask the reader to search the sheet for the name, and they hide that the part belongs to the pin beside it. A wire shows it at a glance.

**Example.** `R1` drawn beside `Q1` with a `DISCHARGE` label on each: a 3.81 mm wire joins them and both labels go.

**How to check.** On each sheet, the groups and limits of `DRAW-52` (at most `DRAW-52.parts_max` parts of at most `DRAW-52.pins_max` drawn pins). For each net of such a group joined to other pieces of the net on the sheet by a label, and to no more than `places_max` places (a hierarchical label counts as a place; a rail named by a label, such as `VCC` or `USB_VBUS`, is a net like any other, ground is not):

- The router of `draw_check` looks for an orthogonal wire from the group's pin or wire to the other piece, as drawn. Bodies and texts keep their clearance margins, another net's wire is crossed only straight and at a cost, and the cost is scored with the `drawing.route` weights of `DRAW-40`. Where every net of the group has a route under `cost_max`, those wires are the fix.
- Without one for each, the group is judged as a whole and moves once: where one part holds a piece of every net, the nearest such part is the partner of all of them, as a protection diode moves to its connector for both data lines, not to the connector for one and the IC for the other. The group's pins are tried at places around each pin and label of the partner, in each quarter turn, nearest first. The first places that keep every margin are routed with the group at its new place, a wire for each net, and the cheapest set is the fix.
- Without a place that fits, the nets that route keep their wires and the finding names the pins to make room beside for the rest.

Capacitors between a rail and ground, alone or side by side across the same two, are joined to the rail's supply pin the same way. They serve the part whose body stands nearest theirs, the next nearest where that one has no room: always when the rail has at most `caps_max` such capacitors on the sheet, else only where a wire is free as drawn. A net that reaches more places is a bus or a shared line, and a label by right. Where it fires, `DRAW-52` and `DRAW-54` do not repeat the same parts.

**Fix.** Wire the part to the other piece along the given path, or move it where the finding says and wire it there; then drop the local labels the wire replaces. A hierarchical or global label stays: it is the sheet's port.

**References.** The drawing guide on labels; catalogue `DRAW-52`, `DRAW-54`, `DRAW-40`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-56"]`, or for one run with `--set DRAW-56.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-56.places_max` | 3 | most places a net joins on its sheet and still wants wires; more is a bus or a shared line, a label by right |
| `DRAW-56.caps_max` | 3 | most capacitors from a rail to ground on a sheet that are always wired to the supply pin; more are wired only where a route is free as drawn, else they may stand as a block of their own |
| `DRAW-56.cost_max` | 20 | routing cost above which the part is moved to its partner rather than wired where it stands |
| `drawing.route.w_len` | 1 | cost per step of wire |
| `drawing.route.w_bend` | 2 | cost per bend |
| `drawing.route.w_cross` | 4 | cost per crossing with another net |
| `drawing.route.w_cross_near` | 8 | cost of a crossing within one step of a pin end or a junction |
| `drawing.route.step` | 2.54 mm | the grid step wire is counted in |
| `drawing.clearance.part` | 1.27 mm | margin around a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | margin around a power or ground symbol and its name |
| `drawing.clearance.text` | 0.635 mm | margin around a field, a label, a pin name or number, a note box |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-56` reports on it.

### `draw-56_whole_part`

<div class="berc-sheet" markdown>
![The test schematic draw-56_whole_part](../../assets/schematics/draw-56_whole_part.svg#only-light){ width="1900" }
![The test schematic draw-56_whole_part](../../assets/schematics/draw-56_whole_part-dark.svg#only-dark){ width="1900" }
</div>

```text
  warning    DRAW-56 #y3q   C1 joins other parts of its net on this sheet by name, where a wire would do: VCC to U1
                            sheet /, part C1, item C1 body
                            related: net /VCC, part U1
                            fix: wire VCC to the wire of U1 at x 76.2 y 50.8 along x 81.28 y 67.31, x 81.28 y 50.8, x 76.2 y 50.8 (21.59 mm, 1 bend); then drop the labels the wires replace
  warning    DRAW-56 #hs8   C2 and C3 join other parts of their net on this sheet by name, where a wire would do: +12V to U2
                            sheet /, part C2, part C3, item C2 body, item C3 body
                            related: net +12V, part U2
                            fix: wire +12V to U2.3 along x 172.72 y 77.47, x 172.72 y 50.8, x 190.5 y 50.8 (44.45 mm, 1 bend); then drop the labels the wires replace
  warning    DRAW-56 #ct3   R3 and R4 join other parts of their nets on this sheet by name, where a wire would do: VBUS to J1; VBUS_S to U4 (also DRAW-52)
                            sheet /, part R3, part R4, item R3 body, item R4 body
                            related: net /VBUS, net /VBUS_S, part J1, part U4
                            fix: wire VBUS to the wire of J1 at x 93.98 y 147.32 along x 76.2 y 142.24, x 93.98 y 142.24, x 93.98 y 147.32 (22.86 mm, 1 bend); wire VBUS_S to the wire of U4 at x 88.9 y 170.18 along x 76.2 y 152.4, x 88.9 y 152.4, x 88.9 y 170.18 (30.48 mm, 1 bend); then drop the labels the wires replace
  warning    DRAW-56 #1mq   R5 joins other parts of its nets on this sheet by name, where a wire would do: D_P to J2; D_N to J2 (also DRAW-52)
                            sheet /, part R5, item R5 body
                            related: net /D_N, net /D_P, part J2
                            fix: move R5 to x 231.14 y 152.4 at 270°, pin 1 on the end of the wire of J2 at x 236.22 y 152.4; wire D_N to the wire of J2 at x 236.22 y 154.94 along x 226.06 y 152.4, x 224.79 y 152.4, x 224.79 y 154.94, x 236.22 y 154.94 (15.24 mm, 2 bends); then drop the labels the wires replace
```

### `draw-56_wire_would_do`

<div class="berc-sheet" markdown>
![The test schematic draw-56_wire_would_do](../../assets/schematics/draw-56_wire_would_do.svg#only-light){ width="1757" }
![The test schematic draw-56_wire_would_do](../../assets/schematics/draw-56_wire_would_do-dark.svg#only-dark){ width="1757" }
</div>

```text
  warning    DRAW-56 #08h   C1 joins other parts of its net on this sheet by name, where a wire would do: +3V3 to U1
                            sheet /, part C1, item C1 body
                            related: net +3V3, part U1
                            fix: wire +3V3 to the wire of U1 at x 101.6 y 57.15 along x 127 y 57.15, x 101.6 y 57.15 (25.4 mm, 0 bends); then drop the labels the wires replace
  warning    DRAW-56 #c22   R1 joins other parts of its net on this sheet by name, where a wire would do: SIG_A to U1
                            sheet /, part R1, item R1 body
                            related: net /SIG_A, part U1
                            fix: wire SIG_A to the wire of U1 at x 86.36 y 76.2 along x 60.96 y 71.12, x 86.36 y 71.12, x 86.36 y 76.2 (30.48 mm, 1 bend); then drop the labels the wires replace
  warning    DRAW-56 #st6   R2 joins other parts of its net on this sheet by name, where a wire would do: SIG_B to U1 (also DRAW-54)
                            sheet /, part R2, item R2 body
                            related: net /SIG_B, part U1
                            fix: move R2 to x 116.84 y 82.55 at 0°, then wire SIG_B to the wire of U1 at x 116.84 y 76.2 along x 116.84 y 77.47, x 116.84 y 76.2 (1.27 mm, 0 bends); then drop the labels the wires replace
```

DRAW-56 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-10_label_column`, `draw-11_vertical_label`, `draw-15_distant_decoupling`, `draw-52_label_islands`, `draw-53_label_share`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-59_bus_breakout_labels`.

<!-- berc:generated-end -->

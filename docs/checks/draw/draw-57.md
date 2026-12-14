# `DRAW-57` The same circuit drawn twice

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** The netlist as a graph, part classes, values, and the power structure.

**What it catches.** One circuit drawn twice or more by hand: two load channels copied part for part on one sheet, or two sheet files that hold the same circuit. Each copy can be drawn as one sheet placed twice, and the finding lists what differs between the copies.

**Why it matters.** Two hand-drawn copies drift apart. A fix made in one copy is easily missed in the other, and a reviewer has to compare them part by part to find out whether a difference is meant. One sheet placed twice keeps the copies alike by construction, and the parts that differ on purpose become visible as fields and ports.

**How to check.** The check compares the board's circuits with each other as graphs, ignoring designators and net names. The parts are the nodes, each with its class, its pin roles, and its value; the nets are the edges, each marked as ground, a rail, a bus, or a signal. A signal net to more than `places_max` parts (8 by default) counts as a bus: copies meet there and the search does not cross it. The search starts from pairs of parts that look alike in their surroundings and grows both copies along signal nets, one part pair at a time, each copy on its own sheet. A copy only counts when both copies match by `same_min` (0.85 by default): the share of the larger copy whose parts pair up, wired alike.

Some repeats are not reported:

- The instances of one sheet file are one drawing: only the first instance is compared, so a sheet placed twice never reports itself.
- A copy needs `parts_min` parts (6 by default), test points and jumpers not counted. Decoupling groups, pull-up rows, and connector pin-outs stay below it.
- Copies on one sheet need `row_parts_min` parts (10 by default). Smaller copies side by side are a row of cells, such as divider rows, mux channels, or level shifter channels, which read well as a table on one sheet.
- Copies whose ports meet at one part on their sheet are lanes of one block, such as SCL and SDA through one dual translator, or CC1 and CC2 at one USB Type-C receptacle. They cannot move to a sheet of their own.

Copies of one circuit found from several starting pairs are reported together in one finding. The differences are listed with what each could become: a value that differs becomes a field of the sheet, a net that differs becomes a port, and a part beside only one copy stays outside the sheet.

**Example.** Two electronic loads, Load A and Load B, are drawn part for part on one sheet, and only the power MOSFET differs. The check proposes one load sheet placed twice, with the MOSFET part number as a field and the set point, enable, and current monitor nets as ports.

**Fix.** Draw the circuit once on a sheet of its own and place that sheet once per copy. Give each instance its own nets through the sheet pins, and its own values through fields. Leave a part that only one copy needs outside the sheet.

**References.** Catalogue `NAME-6`, `DRAW-52`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-57"]`, or for one run with `--set DRAW-57.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-57.parts_min` | 6 | fewest parts in each copy on sheets of their own, test points and jumpers not counted |
| `DRAW-57.row_parts_min` | 10 | fewest parts in each copy when the copies share a sheet: smaller ones side by side are a row of cells (dividers, mux channels, level shifter channels), no sheet of their own |
| `DRAW-57.same_min` | 0.85 | smallest share of the larger copy that matches the other, parts and pins |
| `DRAW-57.places_max` | 8 | most parts on a signal net that a copy reaches through; a net to more is a bus or a shared signal |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-57` reports on it.

### `draw-57_repeated_circuit`

<div class="berc-sheet" markdown>
![The test schematic draw-57_repeated_circuit](../../assets/schematics/draw-57_repeated_circuit.svg#only-light){ width="1870" }
![The test schematic draw-57_repeated_circuit](../../assets/schematics/draw-57_repeated_circuit-dark.svg#only-dark){ width="1870" }
</div>

```text
  suggestion DRAW-57 #bhp   The same circuit is drawn twice: C301 to C303 and R301 to R303 (sheet /Ladder A/) and C401 to C403 and R401 to R403 (sheet /Ladder B/); the copies are alike part for part
                            part C301, part C401
                            related: sheet /Ladder A/, sheet /Ladder B/, part C302, part C303, part C402, part C403, part R301, part R302, part R303, part R401, part R402, part R403
                            fix: draw the circuit once on a sheet of its own and place that sheet twice
                            input in1:00911d7594b23595
  suggestion DRAW-57 #z5h   The same circuit is drawn twice: C101, Q101 and R101 to R104 (sheet /Switch A/) and C201, Q201 and R201 to R204 (sheet /Switch B/); 86 % alike, differences: R104 is 100R, R204 is 1k (a field of the sheet); C202 only beside the second copy (a part outside the sheet)
                            part Q101, part Q201
                            related: sheet /Switch A/, sheet /Switch B/, part C101, part C201, part C202, part R101, part R102, part R103, part R104, part R201, part R202, part R203, part R204
                            fix: draw the circuit once as a sheet used twice: a value that differs becomes a field, a net a port, and an extra part sits outside the sheet
                            input in1:44dd3b82bae49090
```

<!-- berc:generated-end -->

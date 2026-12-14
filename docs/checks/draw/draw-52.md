# `DRAW-52` Label island

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry, part classes.

<!-- berc:facts-end -->

**Looks at.** Part classes, the schematic drawing (geometry).

**What it catches.** A small part whose pins reach the rest of its sheet only through labels: a resistor with a label on each end, a MOSFET with a label on every pin. Several parts wired only to each other (a resistor and its filter capacitor) whose group is joined to the sheet by labels alone are one island and one finding.

**Why it matters.** A schematic is read by following wires. A part tied in by labels alone stands apart from the circuit it serves, and the reader has to search the sheet for each name to learn what it does. A typo in one of the labels leaves the part open with nothing on the sheet to show it.

**Example.** A series resistor drawn alone between `UART_TX_MCU` and `UART_TX`, half a page from both the MCU and the connector: the signal path is cut in two places, and the resistor's purpose is invisible where it stands.

**How to check.** On each sheet, the parts wired to each other form groups; the units of one part are one group. A group is an island when it holds at most `parts_max` parts (3 by default), every symbol in it has at most `pins_max` drawn pins (4), and at least two of its connections carry a local or global label. Power and ground symbols count neither way. A group with a connector or a test point is no island: labels are what they are for. A hierarchical label is the sheet's port and does not count as a label here, so a part that takes a signal in from the parent sheet and passes it to one label is not reported. An IC with a label on every pin is a hub, not an island, by its pin count.

**Fix.** Draw the part wired into the circuit it serves, next to the parts it works with. Keep labels for links between sections and sheets.

**References.** The drawing guide on labels; catalogue `DRAW-53`, `DRAW-54`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-52"]`, or for one run with `--set DRAW-52.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-52.parts_max` | 3 | most parts wired to each other that still make an island; a larger group is a circuit of its own |
| `DRAW-52.pins_max` | 4 | most drawn pins a symbol of an island has: an IC with a label on every pin is a hub, not an island |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-52` reports on it.

### `draw-52_label_islands`

<div class="berc-sheet" markdown>
![The test schematic draw-52_label_islands](../../assets/schematics/draw-52_label_islands.svg#only-light){ width="1431" }
![The test schematic draw-52_label_islands](../../assets/schematics/draw-52_label_islands-dark.svg#only-dark){ width="1431" }
</div>

```text
  suggestion DRAW-52 #mkf   C1 and R2 are wired only to each other and joined to the sheet by labels only (NET_B, NET_C)
                            sheet /, part C1, part R2, item C1 body, item R2 body
                            fix: draw the part wired into the circuit it serves; keep labels for links between sections and sheets
  suggestion DRAW-52 #g0t   R1 is joined to the sheet by labels only (NET_A, NET_B): no wire to another part
                            sheet /, part R1, item R1 body
                            fix: draw the part wired into the circuit it serves; keep labels for links between sections and sheets
```

DRAW-52 also fires on the test schematics of other checks: `draw-28_label_off_wire`, `draw-53_label_share`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`.

<!-- berc:generated-end -->

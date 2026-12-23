# `DRAW-58` Blocks joined by labels where wires would do

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26, TOOL-22 |

**Data it needs:** drawing geometry, part classes.

<!-- berc:facts-end -->

**Looks at.** Part classes, the schematic drawing (geometry).

**What it catches.** A sheet whose blocks (ICs, connectors, sheet symbols, wired groups of more than a few parts) reach each other through labels, where placing the blocks side by side would let wires or buses join them. The finding reports the joins by label as drawn, the joins left in the proposed placement, and the block pairs that gain the most.

**Why it matters.** A wire shows at a glance which pin goes where. A label makes the reader search the sheet for its twin, and a sheet joined mostly by labels reads as a list of parts rather than a circuit. Labels are the right tool for a net that goes to many places, or between sheets; between two blocks that could stand next to each other they only hide the connection.

**How to check.** The sheet is arranged as `berc arrange` does it. A join by label is one more piece of a net that reaches a block or a port: a net drawn in three pieces has two joins. Joins between two pins of the same block are not counted, since no placement removes them. The arrangement places the blocks in columns from several starts, routes each net between neighbour blocks on the grid with the router of `DRAW-56`, and keeps the placement that leaves the fewest joins. The sheet is reported when that placement saves at least `saved_min` joins (3) and at least `share_min` (30 %) of the joins as drawn.

**Fix.** Run `berc arrange` on the sheet and look at its preview (`--svg`). Move the blocks next to their partners as proposed and replace the labels between them with wires or buses. Keep labels for nets that go to many places and for links between sheets.

**References.** Catalogue `DRAW-39`, `DRAW-52`, `DRAW-53`; [arranging a sheet](../../arrange.md).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-58"]`, or for one run with `--set DRAW-58.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.arrange.places_max` | 4 | most places (parts, sheet symbols, ports) a net may reach on its sheet and still be drawn as a wire or a bus between blocks; a net to more places keeps its labels |
| `drawing.arrange.bus_members` | 3 | fewest nets travelling between the same blocks that make a bus |
| `drawing.arrange.starts` | 8 | placements a sheet's arrangement starts from: the drawing, the signal flow, the busiest block, then shuffles of the drawing |
| `drawing.arrange.passes` | 12 | rounds of moving single blocks between columns from each start |
| `DRAW-58.saved_min` | 3 | fewest joins by label between blocks that the proposed placement must turn into wires or buses |
| `DRAW-58.share_min` | 0.3 | smallest share of a sheet's joins by label between blocks that the proposed placement must save |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-58` reports on it.

### `draw-58_labels_between_blocks`

<div class="berc-sheet" markdown>
![The test schematic draw-58_labels_between_blocks](../../assets/schematics/draw-58_labels_between_blocks.svg#only-light){ width="1832" }
![The test schematic draw-58_labels_between_blocks](../../assets/schematics/draw-58_labels_between_blocks-dark.svg#only-dark){ width="1832" }
</div>

```text
  suggestion DRAW-58 #b5v   4 joins by label between blocks; placed as proposed, 0 are left: U1 and J1 (RX, TX); U1 and J2 (EN, FAULT)
                            sheet /
                            related: part J1, part J2, part U1
                            fix: place the blocks side by side as `berc arrange draw-58_labels_between_blocks.kicad_sch` proposes and wire them
                            input in1:440026c1b117ec2b
```

DRAW-58 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-39_bundle_as_labels`.

<!-- berc:generated-end -->

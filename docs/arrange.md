# Arranging a sheet

A sheet drawn in a hurry often joins its parts by labels: each IC sits where there was room, and a pair of labels carries every net between them. `berc arrange` reads a sheet as blocks and the nets between them, and proposes a placement of the blocks in which more of those nets are wires and buses. It writes nothing into the design. Its proposal is what [DRAW-39](checks/draw/draw-39.md) and [DRAW-58](checks/draw/draw-58.md) report from.

## A first run

Point it at a project or a schematic:

```console
$ berc arrange draw-58_labels_between_blocks.kicad_sch
/ (draw-58_labels_between_blocks.kicad_sch): 4 blocks, 4 nets between them, 4 joins by label as drawn, 0 proposed (hub)
  columns  [U1] [J1, J2] [U2]
  net      EN                           1 -> 0  U1, J2
  net      FAULT                        1 -> 0  U1, J2
  net      RX                           1 -> 0  U1, J1
  net      TX                           1 -> 0  U1, J1
```

Each sheet gets a block of lines:

- The first line counts the sheet's blocks, the nets between them, and the joins by label as drawn and as proposed. The name in parentheses is the start the proposal came from.
- `columns` lists the blocks of each column from left to right, each column from top to bottom.
- A `bus` line names a group of nets that travel together, with the blocks it runs between.
- A `net` line gives the joins by label of one net as drawn and as proposed, with the blocks it reaches.

The sheet above, as drawn, joins U1 to J1 and J2 by labels across the page:

![The test schematic draw-58_labels_between_blocks, with U1 joined to J1 and J2 by labels](assets/schematics/draw-58_labels_between_blocks.svg#only-light){ width="733" }
![The test schematic draw-58_labels_between_blocks, with U1 joined to J1 and J2 by labels](assets/schematics/draw-58_labels_between_blocks-dark.svg#only-dark){ width="733" }

The preview of its proposal (`--svg`) puts J1 and J2 in the column next to U1 and wires all four nets:

![The proposal for draw-58_labels_between_blocks: U1 with four wires to J1 and J2 beside it](assets/arrange/draw-58_labels_between_blocks.svg){ width="733" }

## Options

| Option | What it does |
|---|---|
| `--sheet NAME` | Arranges only this sheet, by its name in the parent sheet or its file |
| `--format json` | Prints the whole arrangement: the blocks with their boxes, the nets with their pins, the buses, and the proposal with each routed wire |
| `--svg FILE` | Writes a preview of the proposal: the page, each block's box and name, and the wires routed; with more than one sheet, one file per sheet beside `FILE` |
| `--set NAME=VALUE` | Sets one of the [settings](#settings) for this run |

## Blocks and joins

A block is a part of the sheet that a reader looks for by itself. It is one of these:

- An IC or another part with more than `DRAW-52.pins_max` drawn pins (4)
- A connector
- A sheet symbol
- A group of more than `DRAW-52.parts_max` parts (3) wired to each other

A smaller group, such as a pull-up and its resistor, is not a block. A block takes the name of its main part, the one with the most drawn pins.

A net counts when it reaches at least one block, and at least two blocks or ports in all. Power rails and grounds never count. A net to more than `drawing.arrange.places_max` places (4) keeps its labels whatever the placement: a reset line to six parts is easier to read as labels than as a wire across the sheet.

A join by label is one more piece of a net that reaches a block or a port. A net drawn in three pieces, joined by labels, has two joins. Two pins of the same block joined by a label count as a join too, but no placement removes it.

## Buses

Nets that share a name stem or prefix and reach a common pair of blocks form a bus. `XS0` to `XS3` become `XS[0..3]`, and `SPI_SCK`, `SPI_MOSI`, and `SPI_MISO` become `{SPI_MISO SPI_MOSI SPI_SCK}`. The nets left over form a bus when they reach exactly the same blocks. A bus needs `drawing.arrange.bus_members` nets (3).

## How a placement is chosen

1. The search starts from several placements of the blocks in columns: the drawing as it is, the signal flow from left to right, rings around the busiest block, and shuffles of the drawing.
2. From each start, single blocks move between columns while the estimated joins drop, for up to `drawing.arrange.passes` rounds.
3. The best placements are laid out on the grid. Each column's blocks are stacked and moved toward the height of their partners. The pins of a sheet symbol move to the side of their partners, in their partners' order from top to bottom; the pins of an IC or a connector stay where its symbol has them.
4. Each net is routed between neighbour blocks with the router of `DRAW-56`, weighted by `drawing.route.w_len`, `.w_bend`, `.w_cross`, and `.w_cross_near`. A join with no route under a detour limit keeps its labels.
5. The proposal that leaves the fewest joins, then the fewest bends, crossings, and wire length, is kept. When none leaves fewer joins than the drawing, the drawing is the proposal.

The run is deterministic: the same design and settings always give the same proposal.

## Settings

Set them in the project file, or for one run with `--set drawing.arrange.starts=16`.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.arrange.places_max` | 4 | most places (parts, sheet symbols, ports) a net may reach and still be drawn as a wire or a bus between blocks |
| `drawing.arrange.bus_members` | 3 | fewest nets running between the same blocks that make a bus |
| `drawing.arrange.starts` | 8 | placements the search starts from |
| `drawing.arrange.passes` | 12 | rounds of moving single blocks between columns from each start |

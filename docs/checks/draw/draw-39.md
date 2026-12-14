# `DRAW-39` Nets running together between blocks as single labels

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26, TOOL-22 |

**Data it needs:** drawing geometry, part classes.

<!-- berc:facts-end -->

**Looks at.** Part classes, the schematic drawing (geometry), labels and buses.

**What it catches.** Three or more nets that run between the same blocks of a sheet, each drawn as its own pair of labels, where the sheet's arrangement (`berc arrange`) wires them as one bus. A block is an IC, a connector, a sheet symbol, or a group of more than a few parts wired to each other.

**Why it matters.** A group of single labels makes the reader collect the group by name: `XS0` here, `XS1` across the page, `XS2` somewhere else. A bus says once that the nets travel together and where they go. Rule: [buses for groups of signals that go to many places](../../drawing-guide.md#buses-for-groups-of-signals-that-go-to-many-places).

**How to check.** The sheet is reduced to blocks and the signal nets between them, as `berc arrange` does it. Nets with related names that reach a common pair of blocks form a bundle. Names are related in one of these ways:

- An index on a shared stem: `XS0` to `XS3`.
- A shared prefix or suffix: `EN_A`, `ISET_A`, and `VSET_A`.
- The roles of one known interface, each role once: `METER_CS`, `SPI_MISO`, `SPI_MOSI`, and `SPI_SCK`.

A bus of unrelated signals hides them, so unrelated nets stay single wires for `DRAW-58`. A bundle needs `drawing.arrange.bus_members` nets (3). It is reported when none of its nets is on a drawn bus and the proposed placement wires at least that many of its members.

Members on pins scattered around an IC keep their labels and raise nothing, since no placement brings them together. A net to more than `drawing.arrange.places_max` places (4) is not a candidate: a net that goes everywhere keeps its labels.

**Fix.** Draw the nets as one bus between the blocks, with a vector name (`XS[0..3]`) or a group name (`{SPI_MISO SPI_MOSI SPI_SCK}`). Where the blocks can sit side by side, wire them instead; `berc arrange` shows a placement that does.

**References.** Catalogue `DRAW-58`; [arranging a sheet](../../arrange.md).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-39"]`, or for one run with `--set DRAW-39.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `drawing.arrange.places_max` | 4 | most places (parts, sheet symbols, ports) a net may reach on its sheet and still be drawn as a wire or a bus between blocks; a net to more places keeps its labels |
| `drawing.arrange.bus_members` | 3 | fewest nets travelling between the same blocks that make a bus |
| `drawing.arrange.starts` | 8 | placements a sheet's arrangement starts from: the drawing, the signal flow, the busiest block, then shuffles of the drawing |
| `drawing.arrange.passes` | 12 | rounds of moving single blocks between columns from each start |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-39` reports on it.

### `draw-39_bundle_as_labels`

<div class="berc-sheet" markdown>
![The test schematic draw-39_bundle_as_labels](../../assets/schematics/draw-39_bundle_as_labels.svg#only-light){ width="1833" }
![The test schematic draw-39_bundle_as_labels](../../assets/schematics/draw-39_bundle_as_labels-dark.svg#only-dark){ width="1833" }
</div>

```text
  suggestion DRAW-39 #p05   4 nets run together between U1 and J1 as single labels: D0, D1, D2, D3
                            sheet /, item bus D[0..3]
                            related: part J1, part U1
                            fix: draw them as the bus D[0..3] between those blocks, or as wires where the blocks sit side by side
```

<!-- berc:generated-end -->

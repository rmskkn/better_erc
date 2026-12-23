# `LAY-9` No tooling holes or panel rails planned

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3, CFG-2 |

**Missing:** tooling holes alone, when two opposite edges are free.

**Data it needs:** graph, part classes, layout, project file: LAY-8.assembly.

<!-- berc:facts-end -->

**Looks at.** The board's outline, the pads of its SMD parts, unplated holes, the assembly mode from the project (`assembly` of `LAY-8`) and its panel plan (`panel`).

**What it catches.** A board for machine assembly that the line cannot hold by its edges: parts too close to both pairs of opposite edges, and nothing in the project saying that panel rails are planned.

**Why it matters.** The assembly line transports and clamps the board by its edges; a board with parts within a few millimetres of every edge needs rails added, otherwise it cannot go through the machine. Tooling holes locate the panel in fixtures for printing, testing and depaneling. Finding this when the assembler sends back the order delays the build.

**Example.** A 40 x 25 mm board with connectors overhanging two edges and parts 1 mm from the others, ordered "assembled" without a panel: the assembler adds 5 mm rails with mouse bites, which the connectors' overhang does not allow on those edges, and the order waits for a new panel drawing.

**How to check.** Only for boards the project file marks as machine assembled: `assembly = "machine"` under `[checks."LAY-8"]`; without that setting the check does not run. The box around the outline, also one drawn in a footprint, gives the four edges. Measure how far the copper pads of the machine-placed parts (SMD, fitted, in the position files) are from each edge. One pair of opposite edges with a strip of `strip` free of them is enough to hold the board. With neither pair free, the finding names the nearest part at each edge that is too close, and says when the board has fewer than two unplated round holes that could locate it in a fixture. `panel = "planned"` under `[checks."LAY-9"]` says that rails are planned. A board file with several copies of a part is a panel already, and one without an outline is a draft: neither is looked at. The 1.5 mm of `tooling_hole` is a chosen value.

**Fix.** Plan the panel with the board: rails on the edges where parts allow it, tooling holes and fiducials on the rails, then set `panel = "planned"`. Or keep a clamping strip free on two opposite edges.

**References.** JLCPCB capabilities ("use 5 mm tooling edges, 2 mm tooling holes, and 1 mm fiducials" for its SMT assembly).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-9"]`, or for one run with `--set LAY-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-9.panel` | `open` | whether panel rails are planned for the board, by its own panel file, the fab or the assembler |
| `LAY-9.strip` | 5 mm | how wide a strip along two opposite edges the assembly line needs free of parts |
| `LAY-9.tooling_hole` | 1.5 mm | diameter from which an unplated hole can locate the board in a fixture |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-9` reports on it.

### `lay-9_no_free_edges`

<div class="berc-sheet" markdown>
![The test schematic lay-9_no_free_edges](../../assets/schematics/lay-9_no_free_edges.svg#only-light){ width="799" }
![The test schematic lay-9_no_free_edges](../../assets/schematics/lay-9_no_free_edges-dark.svg#only-dark){ width="799" }
</div>

```text
  suggestion LAY-9 #stw     no two opposite edges free for the assembly line, and no panel rails planned: R1 2 mm from the left edge, R2 2 mm from the right edge and U1 2.8 mm from the top edge, and no tooling holes
                            board lay-9_no_free_edges
                            related: part R1, part R2, part U1
                            strip = 5 mm (derived LAY-9 default)
                            assembly = machine (project lay-9_no_free_edges.berc.toml checks.LAY-8.assembly)
                            tooling holes = 0 (pcb lay-9_no_free_edges.kicad_pcb)
                            fix: plan a panel with rails, tooling holes and fiducials and set panel = "planned", or keep the strip along two opposite edges free
```

<!-- berc:generated-end -->

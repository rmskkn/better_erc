# `LAY-22` Copper or parts too close to the board edge or a V-score

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** zone fill, cut-outs drawn in footprints, parts near a routed edge.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** The board outline, V-score lines, tracks, vias, and the pads of fitted parts.

**What it catches.** Copper closer than 0.5 mm to the board edge or a V-score line, and parts closer than 3 mm to a V-score line.

**Why it matters.** Routing and scoring tolerance moves the edge; copper too close is exposed, cut, or shorted to the next board in a panel. Depaneling bends the board along the score: ceramic capacitors near it crack (often only later, as a short), and parts near any edge can be knocked off in handling or by the clamping strip.

**Example.** An 0805 MLCC 1 mm from a V-score: depaneling by bending cracks it; the crack does not show at test and turns into a leakage path or short on the supply weeks later.

**How to check.** Measure from the edge of each track, via and soldered pad to the outline on `Edge.Cuts` and to the V-score lines; all copper below `copper` is one finding for the board, with the nearest nets and parts first. A V-score line is a straight line on a layer named for it (`V-Cut`, `V-Score`), or one with a text such as `V-CUT` on the same layer within 10 mm of an end. Parts with a pad closer than `parts` to a V-score line are a second finding. Set `edge = "scored"` where the outline itself is scored in the fab's panel: parts are then measured to the outline too. The fill of zones is not measured: the board editor keeps it back by the edge clearance of the design rules. Connectors, mounting holes, test points, castellated pads, pads over the edge, pads beside a cutout of their own footprint and footprints kept out of the BOM are left out. The fab's own minimums (0.2 mm from routed edges and 0.4 mm from V-cut edges at JLCPCB) are a floor, not a target. The 0.5 mm of `copper` and the 3 mm of `parts` are chosen values above them.

**Fix.** Pull copper and parts back from edges and scores; orient MLCCs parallel to the score line when they must be near it; use routed tabs instead of V-scores near sensitive parts.

**References.** JLCPCB capabilities (outline: copper clearance from routed and V-cut edges); KiCad PCB "Design rules checking" ("Board edge clearance violation").

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-22"]`, or for one run with `--set LAY-22.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-22.copper` | 0.5 mm | least distance from tracks, vias and pads to the board edge or a V-score line |
| `LAY-22.parts` | 3 mm | least distance from the pads of a part to a V-score line, where the board bends when it is broken out |
| `LAY-22.edge` | `routed` | how the board outline is cut: routed, or scored, which makes every edge a V-score line |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-22` reports on it.

### `lay-22_board_edge`

<div class="berc-sheet" markdown>
![The test schematic lay-22_board_edge](../../assets/schematics/lay-22_board_edge.svg#only-light){ width="912" }
![The test schematic lay-22_board_edge](../../assets/schematics/lay-22_board_edge-dark.svg#only-dark){ width="912" }
</div>

```text
  warning    LAY-22 #gaw    copper closer than 0.5 mm to where the board is cut: tracks or vias of /GND (0.3 mm) and /SIG (0.3 mm); pads of R1 (0.3 mm)
                            board lay-22_board_edge
                            related: net /GND, net /SIG, part R1
                            copper = tracks or vias of /GND (0.3 mm) and /SIG (0.3 mm); pads of R1 (0.3 mm) (pcb lay-22_board_edge.kicad_pcb)
                            limit = 0.5 mm (derived LAY-22 default)
                            fix: move the copper back, and set the board edge clearance in the design rules so that zones keep it too
                            input in1:f81875561851614b
  warning    LAY-22 #pg4    closer than 3 mm to a V-score line: C1 (1 mm); breaking the board out bends it there and can crack ceramic capacitors
                            part C1
                            distance = C1 (1 mm) (pcb lay-22_board_edge.kicad_pcb)
                            limit = 3 mm (derived LAY-22 default)
                            fix: move the parts back, turn ceramic capacitors parallel to the line, or separate the boards with routed tabs there
                            input in1:6f69def8bb9060fb
```

<!-- berc:generated-end -->

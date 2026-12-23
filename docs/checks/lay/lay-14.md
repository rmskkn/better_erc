# `LAY-14` Creepage and clearance across high voltage and isolation barriers

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** high-voltage nets, zone fill, inner layers, pairs with a cutout between them.

**Data it needs:** graph, part classes, rails, signal following, layout, project file: LAY-14.distance.

<!-- berc:facts-end -->

**Looks at.** The nets on each side of the isolation barriers, the pads, tracks and vias of these nets on the top and the bottom, the cutouts of the board, and the required distance from the project (`distance` of `LAY-14`).

**What it catches.** Pads, tracks and vias on two sides of an isolation barrier (digital isolator, optocoupler, isolated DC-DC) closer than the required distance, and parts across the barrier whose own pads are closer than that.

**Why it matters.** An isolated interface is only as isolated as its narrowest copper gap. A ground pour that creeps under an isolator, a via placed in the barrier, or a trace routed across it reduces the creepage to whatever the layout left, and the board fails its hipot test or, worse, passes it new and fails in a dirty, humid installation. The barrier is also a safety feature on mains- or high-voltage-connected products.

**Example.** An isolated CAN interface with a digital isolator whose wide-body package is specified with about 8 mm creepage pin to pin: a ground via of the bus side placed under the package, 1.5 mm from a logic-side pad, reduces the board's creepage to 1.5 mm, whatever the isolator is rated for.

**How to check.** Set the distance that the standard of the application asks for, in mm, as `distance` under `[checks."LAY-14"]`: it depends on the working voltage, the kind of insulation, the pollution degree, the altitude and the material group. Without it the check does not run. The parts with a barrier inside tell which grounds are kept apart, and every net follows the parts it is on to one side. The closest copper of the two sides on the top and on the bottom is measured between pads, tracks, vias and the fills of zones. A part across the barrier with narrower pads gets its own finding, and the copper between its pads is then left out of the other one. Where a cutout lies between two pieces of copper the surface path is longer than the straight line, and the pair is not judged. A zone that was never filled is no finding: a note names it when its outline comes closer than the distance. Fill the zones and save the board to have them measured. Inner layers and the distance between high-voltage nets on one side of a barrier are not judged. A pad whose copper cannot be measured, such as a custom pad drawn with arcs, is left out.

**Fix.** A copper keep-out across the full barrier on all layers, a slot under the part where creepage is short, parts with the right package rating; the required distances from the applicable safety standard.

**References.** IPC-2221B (conductor spacing by voltage); IEC 62368-1 (creepage and clearance for insulation), by title; KiCad PCB "Rule areas (keepouts)".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-14"]`, or for one run with `--set LAY-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-14.distance` | 8 mm | the distance the standard of the application asks for along the surface between the two sides of an isolation barrier, for its voltage, insulation, pollution degree and material group |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-14` reports on it.

### `lay-14_barrier_distance`

<div class="berc-sheet" markdown>
![The test schematic lay-14_barrier_distance](../../assets/schematics/lay-14_barrier_distance.svg#only-light){ width="1658" }
![The test schematic lay-14_barrier_distance](../../assets/schematics/lay-14_barrier_distance-dark.svg#only-dark){ width="1658" }
</div>

```text
  error      LAY-14 #sjw    copper on the /GND side and on the /GND_ISO side of the barrier is 1.4 mm apart on the top, and 6 mm is required: a track of /LINK and the zone of /GND, at x 162 y 146.45
                            net /GND, net /GND_ISO
                            related: net /LINK
                            measured = 1.4 mm (pcb lay-14_barrier_distance.kicad_pcb)
                            required = 6 mm (project lay-14_barrier_distance.berc.toml checks.LAY-14.distance)
                            fix: keep a strip of the required width free of copper on all layers along the whole barrier
  error      LAY-14 #gkz    the pads of C1 between /GND and /GND_ISO are 3.4 mm apart on the top, and 6 mm is required: pad C1.1 on /GND and pad C1.2 on /GND_ISO
                            part C1
                            related: net /GND, net /GND_ISO, pin C1.1, pin C1.2
                            measured = 3.4 mm (pcb lay-14_barrier_distance.kicad_pcb)
                            required = 6 mm (project lay-14_barrier_distance.berc.toml checks.LAY-14.distance)
                            fix: a package with a wider body, or a slot in the board between its two rows of pads
```

<!-- berc:generated-end -->

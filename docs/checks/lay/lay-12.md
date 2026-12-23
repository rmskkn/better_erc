# `LAY-12` Big THT pads into a plane without thermal relief

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3 |

**Missing:** the zone's outline stands in for its fill.

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** Plated holes with their nets and drill sizes, the zones over them, and the zone connection set on the pad, its footprint or the zone.

**What it catches.** Through-hole pads with a big drill (connector pins, screw terminals, power THT parts) connected solidly to a copper plane on one or more layers.

**Why it matters.** The plane draws heat out of the joint faster than the iron or the wave can put it in: the solder does not wet the barrel, the joint is cold or needs so much heat that the part or the board is damaged. Thermal spokes limit the heat flow while keeping the electrical connection.

**Example.** The ground pins of a DB-9 connector connect solidly to the plane: soldering them by hand is hard, and thermal relief on those pins fixes it.

**How to check.** Each plated hole of at least `drill` on a fitted part: on every copper layer, take the zone of the highest priority over the pad's centre. It counts when it is on the pad's net, its outline has an area of at least `plane`, and the connection in effect is solid: the pad's own setting, else the footprint's, else the zone's. One finding for each part lists the pads, the net and the number of layers. Teardrops, press-fit pins, castellated edges, mounting holes and test points are left out, and so are thinner holes (thin leads, shell tabs, thermal vias). The 0.8 mm of `drill` and the 200 mm² of `plane` are chosen values.

**Fix.** Thermal relief on through-hole pads: `Reliefs for PTH` as the zone's pad connection keeps SMD pads solid. Solid connection only for high-current or RF pads where it is needed, with the extra soldering effort planned.

**References.** Wikipedia, Thermal relief ([en.wikipedia.org/wiki/Thermal_relief](https://en.wikipedia.org/wiki/Thermal_relief)); KiCad PCB "Working with zones".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-12"]`, or for one run with `--set LAY-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-12.drill` | 0.8 mm | hole width from which a through-hole pad counts as big; below it are thin leads, shell tabs and thermal vias |
| `LAY-12.plane` | 200 mm² | zone outline area from which a zone counts as a plane that draws the heat away |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-12` reports on it.

### `lay-12_solid_pads`

<div class="berc-sheet" markdown>
![The test schematic lay-12_solid_pads](../../assets/schematics/lay-12_solid_pads.svg#only-light){ width="1394" }
![The test schematic lay-12_solid_pads](../../assets/schematics/lay-12_solid_pads-dark.svg#only-dark){ width="1394" }
</div>

```text
  warning    LAY-12 #mkm    J1 joins planes without thermal relief: pad 2 into /GND on 1 layer
                            part J1
                            related: net /GND, pin J1.2
                            solid connection = set by the zone (pcb lay-12_solid_pads.kicad_pcb)
                            plane = from 200 mm² (derived LAY-12 default)
                            fix: thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the pad's own setting; keep a solid joint only where the current needs it
  warning    LAY-12 #n9z    J3 joins planes without thermal relief: pad 1 into /VMAIN on 1 layer
                            part J3
                            related: net /VMAIN, pin J3.1
                            solid connection = set by the footprint (pcb lay-12_solid_pads.kicad_pcb)
                            plane = from 200 mm² (derived LAY-12 default)
                            fix: thermal relief on through-hole pads: the zone's pad connection `Reliefs for PTH`, or the pad's own setting; keep a solid joint only where the current needs it
```

<!-- berc:generated-end -->

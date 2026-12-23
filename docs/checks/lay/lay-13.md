# `LAY-13` Track barely touching a via or pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** slivers under a pour of the same net, track to track, nets with padstack or arc-drawn pads.

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The tracks, vias and pads of each net on the board, with their shapes and layers, and the fills of the net's zones.

**What it catches.** A track that connects to a via or pad only by a sliver: it overlaps the copper by a small part of its width, and no other copper joins the two sides of the net.

**Why it matters.** Such a contact looks connected on the screen, and it is as thin as it is drawn. The etch takes a little off both edges, so a track end that clips a pad by 0.02 mm may come out open, or as a hairline that opens under current or thermal cycling. It happens when a part is exchanged for a smaller package and the old track stays, when a via is moved after routing, or when a track is dragged and snaps to the wrong point.

**Example.** A 0.2 mm track ending at the edge of a via's 0.6 mm annular ring, overlapping it by 0.03 mm after the via was nudged to make room: DRC clean, the board works on some units and not on others.

**How to check.** For each track on a via or pad of its net, measure how far its copper reaches into the other. Half the width is full marks: the middle of the track is on the copper. Below `overlap` of the width it is a sliver. A track or via on a pour of its net must reach into the fill by the same share, unless it runs along the edge of the pour. A pad and a pour must share a joint as wide as the narrowest copper the zone allows (`min_thickness`), as a thermal spoke does. Then see what else joins the two sides: well-connected tracks, vias and pads, and the fills. A sliver is reported when it alone holds pads of the net together, once for each part of the net it holds, with its widest contact. Fill the zones and save the board first: in a zone that was never filled the joints are not known, so it joins everything that touches its outline, and a sliver there is not reported. A narrow neck inside a fill is not judged. A net with a pad that has another shape on each layer, or a custom pad drawn with arcs, is left out, and two tracks that barely meet are not judged. The 33 % of `overlap` is a chosen value.

**Fix.** Draw the track to the middle of the via or pad; teardrops add margin at the junction.

**References.** KiCad PCB "Teardrops" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#editing-teardrops)); IPC-2221B (annular ring and conductor geometry), by title.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-13"]`, or for one run with `--set LAY-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-13.overlap` | 33 % | share of a track's width by which it must reach into the pad, via or pour, 50 % at most: there the middle of the track is on the edge of the copper |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-13` reports on it.

### `lay-13_sliver_contacts`

<div class="berc-sheet" markdown>
![The test schematic lay-13_sliver_contacts](../../assets/schematics/lay-13_sliver_contacts.svg#only-light){ width="1516" }
![The test schematic lay-13_sliver_contacts](../../assets/schematics/lay-13_sliver_contacts-dark.svg#only-dark){ width="1516" }
</div>

```text
  error      LAY-13 #78h    a track of /A reaches only 0.03 mm into pad R1.2 on F.Cu, and nothing else joins R1.2 to the rest of the net
                            net /A, pin R1.2
                            place = x 118.78 y 100 (pcb lay-13_sliver_contacts.kicad_pcb)
                            overlap needed = 0.07 mm (derived LAY-13 default)
                            fix: draw the track to the middle of the pad or via
  error      LAY-13 #p63    a track of /B reaches only 0.03 mm into a via on F.Cu, and nothing else joins R2.2 to the rest of the net
                            net /B, pin R2.2
                            place = x 110 y 105 (pcb lay-13_sliver_contacts.kicad_pcb)
                            overlap needed = 0.07 mm (derived LAY-13 default)
                            fix: draw the track to the middle of the pad or via
  error      LAY-13 #0d8    a track of /G reaches only 0.03 mm into the fill of the zone of /G on F.Cu, and nothing else joins R7.2 to the rest of the net
                            net /G, pin R7.2
                            place = x 112 y 130 (pcb lay-13_sliver_contacts.kicad_pcb)
                            overlap needed = 0.07 mm (derived LAY-13 default)
                            fix: draw the track well into the pour, or move the edge of the zone so that its fill covers the joint
  error      LAY-13 #d7x    pad R8.2 touches the fill of the zone of /H over only 0.1 mm on F.Cu, and nothing else joins R8.2 to the rest of the net
                            net /H, pin R8.2
                            place = x 118.78 y 134.58 (pcb lay-13_sliver_contacts.kicad_pcb)
                            overlap needed = 0.25 mm (pcb lay-13_sliver_contacts.kicad_pcb)
                            fix: draw the track well into the pour, or move the edge of the zone so that its fill covers the joint
```

<!-- berc:generated-end -->

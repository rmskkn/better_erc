# `LAY-15` Mounting holes without a decision

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3 |

**Missing:** part bodies under the screw; zones count by their outline.

**Data it needs:** graph, part classes, rails, layout.

<!-- berc:facts-end -->

**Looks at.** Mounting holes on the board (by the part's class, or by the name of a footprint that is not in the schematic), their nets and no-connect flags, and the pads, tracks, vias, zones and rule areas around them.

**What it catches.** A mounting hole whose connection was never decided (plated but on no net, so neither grounded nor isolated on purpose), and copper of another net on an outer layer under the screw's washer or head.

**Why it matters.** A screw connects the board to the chassis whether intended or not. A plated hole with copper around it but no net is an unplanned antenna or an unplanned ground path; a track under the washer is shorted to the chassis when the screw is tightened or cut through over time. The grounding decision (chassis ground, through an RC, or isolated) belongs in the design, not to whoever assembles the box.

**Example.** An M3 screw (washer 7 mm in diameter) in a hole with a 6 mm keep-out: the washer overlaps a ground-adjacent 3.3 V track on the top layer; the solder mask is the only insulation and the screw's rotation scrapes it.

**How to check.** A plated hole on no net is a finding, unless its pin in the schematic has a no-connect flag. The screw size comes from the footprint's name (`M3`), else from the largest screw that fits the hole with little play. Pads, tracks, vias and zones of another net within the radius of the washer around the hole, on the top or the bottom, are a finding; `fastener = "head"` takes the bare screw head instead. Zones count by their fill. One that was never filled counts by its outline: not where a rule area keeps the pour out, nor where the hole's own pad and the clearance hold it back. Ground copper around a hole on no net is left out. Both faults of one hole are one finding.

**Fix.** Decide per hole: on the chassis or ground net with a pad for the washer, or NPTH with a keep-out sized for the washer plus tolerance.

**References.** Ott chapter 3 (grounding) and chapter 16; KiCad PCB "Rule areas (keepouts)"; washer sizes: ISO 7089; pan head sizes: DIN 7985.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-15"]`, or for one run with `--set LAY-15.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-15.fastener` | `washer` | what presses on the board around a hole: the screw's washer (ISO 7089), or its bare pan head (DIN 7985) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-15` reports on it.

### `lay-15_mounting_holes`

<div class="berc-sheet" markdown>
![The test schematic lay-15_mounting_holes](../../assets/schematics/lay-15_mounting_holes.svg#only-light){ width="1330" }
![The test schematic lay-15_mounting_holes](../../assets/schematics/lay-15_mounting_holes-dark.svg#only-dark){ width="1330" }
</div>

```text
  warning    LAY-15 #849    H1 is a plated hole on no net, so neither grounded nor isolated on purpose
                            part H1
                            hole = 3.2 mm (pcb lay-15_mounting_holes.kicad_pcb)
                            fastener = washer (derived LAY-15 default)
                            fix: connect the hole to ground or the chassis net, or make it unplated, or put a no-connect flag on its pin
  warning    LAY-15 #see    the washer of an M3 screw in H2 (7 mm) covers a track of /SIG on the top
                            part H2
                            related: net /SIG
                            hole = 3.2 mm (pcb lay-15_mounting_holes.kicad_pcb)
                            fastener = washer (derived LAY-15 default)
                            fix: keep other copper and parts out of the circle under the screw, with a rule area on both outer layers
  warning    LAY-15 #1m7    the washer of an M3 screw in H3 (7 mm) covers pad 1 of R1 (/SIG) on the top
                            part H3
                            related: net /SIG, part R1, pin R1.1
                            hole = 3.2 mm (pcb lay-15_mounting_holes.kicad_pcb)
                            fastener = washer (derived LAY-15 default)
                            fix: keep other copper and parts out of the circle under the screw, with a rule area on both outer layers
  warning    LAY-15 #cvr    the washer of an M3 screw in H7 (7 mm) covers the zone of /VMAIN on the top
                            part H7
                            related: net /VMAIN
                            hole = 3.2 mm (pcb lay-15_mounting_holes.kicad_pcb)
                            fastener = washer (derived LAY-15 default)
                            fix: keep other copper and parts out of the circle under the screw, with a rule area on both outer layers
```

<!-- berc:generated-end -->

# `LAY-17` Decoupling capacitor far from its pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, NET-7 |

**Missing:** routed length, the ground via, rails that `DEC-7` already reports.

**Data it needs:** graph, part classes, rails, values, layout.

<!-- berc:facts-end -->

**Looks at.** The supply pins and the capacitors of each rail, paired as in [`DEC-7`](../dec/dec-7.md), and where their pads are on the board.

**What it catches.** A supply pin with no decoupling capacitor near it on the board, although the schematic has enough capacitors for the rail: they are centimetres away, or in a row somewhere else.

**Why it matters.** A decoupling capacitor works by providing current with a small loop inductance; every millimetre of track adds inductance and makes the capacitor useless at the frequencies it was meant for. A schematic with a 100 nF on every pin and a layout with all of them in a row at the board edge is the classic result.

**Example.** An MCU with four VDD pins and four 100 nF capacitors placed together 20 mm away near the regulator: at 100 MHz the tracks' inductance dominates and the pins see almost no decoupling; MT-101 asks for the small capacitor "as physically close to the power pins" as possible, with short connections to the ground plane.

**How to check.** On each rail with a capacitor for every supply pin (a rail with fewer is a finding of `DEC-7`), take the distance from each supply pin's pad to the nearest pad of a capacitor on that rail, edge to edge in a straight line, on either side of the board. Any capacitor to ground counts, except polarized ones above `DEC-7.max_decoupling`. A pin farther than `distance` from all of them is reported, one finding for each part and rail. Supply pins of connectors are left out. The length of the track and the way to the ground via need a look by eye. The 6 mm of `distance` is a chosen value.

**Fix.** Place the small capacitor next to its pin on the same side, power path through the capacitor pad to the pin, a short via to ground at the capacitor.

**References.** MT-101 (local decoupling placement, Figure 6); Ott chapter 11.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-17"]`, or for one run with `--set LAY-17.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-17.distance` | 6 mm | the farthest the nearest capacitor may be from a supply pin, from pad edge to pad edge |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-17` reports on it.

### `lay-17_far_capacitor`

<div class="berc-sheet" markdown>
![The test schematic lay-17_far_capacitor](../../assets/schematics/lay-17_far_capacitor.svg#only-light){ width="1129" }
![The test schematic lay-17_far_capacitor](../../assets/schematics/lay-17_far_capacitor-dark.svg#only-dark){ width="1129" }
</div>

```text
  warning    LAY-17 #zn3    no decoupling capacitor on /+3V3 close to U1: U1.5 is 7.72 mm from C1, the nearest capacitor
                            net /+3V3, part U1
                            related: part C1, pin U1.5
                            distance = at most 6 mm (derived LAY-17 default)
                            positions = pad edge to pad edge (pcb lay-17_far_capacitor.kicad_pcb)
                            fix: move a small capacitor of the rail next to the pin, on the same side of the board, with a short via to ground
```

LAY-17 also fires on the test schematics of other checks: `lay-16_narrow_supply_tracks`.

<!-- berc:generated-end -->

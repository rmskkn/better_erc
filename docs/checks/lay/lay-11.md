# `LAY-11` Small parts too close for hand assembly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** larger parts beside a small one.

**Data it needs:** graph, part classes, layout, project file: LAY-8.assembly.

<!-- berc:facts-end -->

**Looks at.** The pads of the fitted chip parts of 0402 and under on each side of the board, by their footprint names, and the assembly mode from the project (`assembly` of `LAY-8`).

**What it catches.** Clusters of 0402 and smaller parts placed closer together than a soldering iron or tweezers can work, on a board that is assembled by hand (prototypes, small series, rework).

**Why it matters.** Machine placement is happy with 0.2 mm gaps; a person with an iron is not. Dense clusters on a hand-built prototype take hours, bridge, and get damaged in rework. The extra space costs little on most boards.

**Example.** A prototype meant for hand assembly has its 0402 resistors and capacitors in a tight cluster around an IC, although there is free board area beside them. Spreading them out makes room for the iron and the tweezers.

**How to check.** Only for boards the project file marks as hand assembled: `assembly = "hand"` under `[checks."LAY-8"]`; without that setting the check does not run. Measure the gap between the pads of neighbouring small parts on one side. Parts closer than `gap` form a cluster, and clusters of at least `cluster` parts are reported in one finding for the board, the largest first. Copper between the parts does not matter here, so the fill of the zones changes nothing. Larger parts beside a small one are not judged. The 0.4 mm of `gap` and the four parts of `cluster` are chosen values.

**Fix.** Spread the parts where the layout allows; use 0603 where density is not the constraint.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-11"]`, or for one run with `--set LAY-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-11.gap` | 0.4 mm | copper to copper between the pads of two small parts, below which an iron or tweezers do not fit between them |
| `LAY-11.cluster` | 4 | small parts packed that closely from which they are reported; the end parts of a pair stay reachable from outside |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-11` reports on it.

### `lay-11_tight_small_parts`

<div class="berc-sheet" markdown>
![The test schematic lay-11_tight_small_parts](../../assets/schematics/lay-11_tight_small_parts.svg#only-light){ width="1720" }
![The test schematic lay-11_tight_small_parts](../../assets/schematics/lay-11_tight_small_parts-dark.svg#only-dark){ width="1720" }
</div>

```text
  suggestion LAY-11 #h8k    4 parts of 0402 and under stand less than 0.4 mm from the next one, too close to solder by hand: R1, R2, R3 and R4
                            board lay-11_tight_small_parts
                            related: part R1, part R2, part R3, part R4
                            smallest gap = 0.3 mm (pcb lay-11_tight_small_parts.kicad_pcb)
                            gap = 0.4 mm (derived LAY-11 default)
                            assembly = hand (project lay-11_tight_small_parts.berc.toml checks.LAY-8.assembly)
                            fix: spread the parts where there is room, or use 0603 parts; on a board a machine places, set assembly = "machine"
```

<!-- berc:generated-end -->

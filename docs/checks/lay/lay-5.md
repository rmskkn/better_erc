# `LAY-5` Stitching vias

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on TOOL-3, CFG-2 |

**Missing:** a ground via beside each signal via that changes layers; fill islands and the actual fill.

**Data it needs:** graph, rails, layout, project file: LAY-5.frequency.

<!-- berc:facts-end -->

**Looks at.** The fills of the ground zones on each copper layer, the vias and plated holes of their nets, the permittivity in the stackup, and the highest frequency on the board from the project (`frequency` of `LAY-5`).

**What it catches.** Ground pours on two layers joined by too few vias: a place farther from any ground via than a grid of six vias per wavelength of the highest frequency would leave, so that the two planes can resonate as a cavity.

**Why it matters.** Two planes form a parallel-plate cavity with resonances whose wavelength is set by the board size. Fast edges switching between layers (a signal via changing reference planes) inject current into that cavity; without stitching vias nearby, it rings and radiates from the board edge. Pours on outer layers connected at one point are worse: they become patch antennas.

**Example.** A board with 0.35 ns clock edges has content up to about 1 GHz. In FR-4 (εr around 4.3) the wavelength at 1 GHz is about 300 mm / √4.3 ≈ 145 mm, so six vias per wavelength means a ground via at least every 24 mm across the plane pair, and next to every signal via that changes reference planes.

**How to check.** Set the highest frequency with real content under `[checks."LAY-5"]`, in MHz: 0.35 divided by the rise time of the fastest edges. Without it the check does not run. The via spacing is the wavelength in the board divided by `per_wavelength`. For each ground net, take the pours on two layers that follow one another, and find the place with copper of both that is farthest from every via and plated hole joining them. It is reported when it is farther away than the middle of a square of vias at that spacing, once for each net. A zone that was never filled is taken to reach its outline, less the zones of other nets and rule areas: fill the zones and save the board before the check. Not judged: a ground via beside each signal via that changes layers, and islands of the fill that hang on one via. The six vias per wavelength and the εr of 4.3 are chosen values: set `epsilon` from the data of the laminate.

**Fix.** Stitch ground pours on a grid at the computed spacing, along board edges, and next to every via where a fast signal changes layers.

**References.** The catalogue's video ([youtu.be/kdCJxdR7L_I](https://youtu.be/kdCJxdR7L_I)); Ott chapter 16.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LAY-5"]`, or for one run with `--set LAY-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LAY-5.frequency` | 1000 MHz | the highest frequency with real content on the board: 0.35 / rise time of its fastest edges |
| `LAY-5.per_wavelength` | 6 | ground vias wanted in each wavelength |
| `LAY-5.epsilon` | 4.3 | relative permittivity of the board, where the stackup of the board file gives none |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LAY-5` reports on it.

### `lay-5_ground_stitching`

<div class="berc-sheet" markdown>
![The test schematic lay-5_ground_stitching](../../assets/schematics/lay-5_ground_stitching.svg#only-light){ width="1044" }
![The test schematic lay-5_ground_stitching](../../assets/schematics/lay-5_ground_stitching-dark.svg#only-dark){ width="1044" }
</div>

```text
  warning    LAY-5 #ccp     the /GND pours on F.Cu and B.Cu have no via between them within 76.5 mm of x 178.31 y 110.04; at 1000 MHz they need one at least every 24.1 mm
                            net /GND
                            frequency = 1000 MHz (project lay-5_ground_stitching.berc.toml checks.LAY-5.frequency)
                            permittivity = 4.3 (derived LAY-5 default)
                            vias per wavelength = 6 (derived LAY-5 default)
                            fix: ground vias on a grid of this spacing over the pours, along the board edge and beside each via of a fast signal that changes layers
```

<!-- berc:generated-end -->

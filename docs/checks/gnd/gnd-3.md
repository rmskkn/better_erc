# `GND-3` Analog and digital grounds joined at more than one point, or not at all

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** Analog and digital ground nets, the parts that join them.

**What it catches.** A design with separate analog and digital ground nets (`AGND`, `DGND`) that are tied together by two or more parts (0 Ω, ferrites, net ties, a mixed-signal IC's AGND and DGND pins on different nets), or by none.

**Why it matters.** One plane needs no joint. Grounds that are split all the same need exactly one: with two or more, the plane between the joints carries digital return current through the analog side, which the split was meant to prevent; with none, the analog side floats and every signal crossing finds its return through parasitic paths. Both give noise and offsets that move with digital activity.

**Example.** A board with an ADC that has separate AGND and DGND pins (ADS1256 class), both pins tied at the part as the datasheet says, plus a 0 Ω `NT1` near the regulator and a ferrite under the MCU: three joints between `AGND` and `DGND`, three loops.

**How to check.** Parts and net ties with one pin on each of the two ground nets, plus IC pins (AGND/DGND roles) that join them; exactly one is expected (or zero if the project says the grounds are one plane by naming only).

The local ground of a single regulator, as `GND-1` describes it, is not reported: only the parts of that regulator are on it, and one joint takes it to the power ground. The regulator's own pins on both grounds do not count as a second joint. A second IC on that ground or a second joint brings the finding back.

**Fix.** One plane and no split (`GND-1`). The local ground of a single regulator keeps one joint, to its power ground.

**References.** MT-031 "Separating analog and digital ground planes", "Grounding and decoupling mixed-signal ICs with low digital currents" (AGND and DGND pins joined at the part); SLYT499; SLYT512.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only GND-3` reports on it.

### `gnd-3_split_ground_joints`

<div class="berc-sheet" markdown>
![The test schematic gnd-3_split_ground_joints](../../assets/schematics/gnd-3_split_ground_joints.svg#only-light){ width="2471" }
![The test schematic gnd-3_split_ground_joints](../../assets/schematics/gnd-3_split_ground_joints-dark.svg#only-dark){ width="2471" }
</div>

```text
  warning    GND-3 #gqs     AGND is joined to GND at 3 points (FB1, NT1 and U1): digital return current flows through the analog side
                            net AGND, net GND, part FB1, part NT1, part U1
                            fix: one plane and no split (GND-1); a local ground of a single regulator keeps one joint, to its power ground
  warning    GND-3 #me2     GNDA is joined to GND nowhere: the analog side floats and its signals return through parasitic paths
                            net GND, net GNDA
                            fix: one plane and no split (GND-1); a local ground of a single regulator keeps one joint, to its power ground
```

GND-3 also fires on the test schematics of other checks: `draw-1_ground_direction`, `gnd-1_regulator_grounds`, `gnd-7_two_bonds`, `lay-5_ground_stitching`.

<!-- berc:generated-end -->

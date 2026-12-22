# `LIB-27` 3D model turned by an odd angle

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-21 |

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The board file: the rotation and visibility of each placed footprint's 3D model entries. The model file itself is not read.

**What it catches.** A shown model entry whose `rotate` is not a multiple of 90° about some axis, one finding per library footprint with all its parts. Hidden models are left out.

**Why it matters.** Packages are drawn square to their footprint. An odd angle is almost always a typo or a model fitted by eye; the few real cases (a part mounted at an angle) are worth a look anyway.

**Example.** `rotate (xyz 0 0 45)` left from a trial.

**How to check.** The entry's `rotate`, each angle to a millionth of a degree; better_erc: `berc fp model`.

**Fix.** Turn the model by a right angle, or rotate the footprint on the board instead.

**References.** None.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-27` reports on it.

### `lib-27_turned_model`

<div class="berc-sheet" markdown>
![The test schematic lib-27_turned_model](../../assets/schematics/lib-27_turned_model.svg#only-light){ width="1103" }
![The test schematic lib-27_turned_model](../../assets/schematics/lib-27_turned_model-dark.svg#only-dark){ width="1103" }
</div>

```text
  warning    LIB-27 #wrg    Fixture:Hdr_Turned45 (J1, J2): 3D model turned by an angle that is not a multiple of 90°: hdr_5mm.step by 0 0 45
                            part J1, part J2
                            rotate = hdr_5mm.step by 0 0 45 (pcb lib-27_turned_model.kicad_pcb)
                            fix: turn the model by right angles in the library footprint, or rotate the footprint on the board instead
                            input in1:4f6f9179eef1791b
  warning    LIB-27 #ch7    Fixture:Hdr_ShellTilted (J4): 3D model turned by an angle that is not a multiple of 90°: hdr_shell.step by 89.5 0 0
                            part J4
                            rotate = hdr_shell.step by 89.5 0 0 (pcb lib-27_turned_model.kicad_pcb)
                            fix: turn the model by right angles in the library footprint, or rotate the footprint on the board instead
                            input in1:c5e3de0efbdabde9
```

<!-- berc:generated-end -->

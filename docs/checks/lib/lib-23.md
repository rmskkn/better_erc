# `LIB-23` 3D model out of the courtyard

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-12 |

**Missing:** VRML and other non-STEP models are not measured; linked boards.

**Data it needs:** graph, layout, libraries. **Folds in:** [`LAY-3`](../lay/lay-3.md).

<!-- berc:facts-end -->

**Looks at.** The courtyard of each placed footprint in the board file, and its shown 3D models that could be read.

**What it catches.** A model that, seen from above and placed as KiCad places it, reaches past the footprint's courtyard (`F.CrtYd`). The finding gives how far. A footprint without a courtyard is left alone.

**Why it matters.** The courtyard is what the DRC keeps parts apart by. A body wider than the courtyard means either the courtyard is too small (parts placed to it collide) or the model sits wrong on the footprint (offset or turned), so the 3D view and the STEP export show a board that will not be built that way.

**Example.** A connector model offset by its own origin's distance from the first pin: the body hangs 2 mm out of one side of the courtyard.

**How to check.** Every vertex of the placed model's mesh, projected down, tested against the courtyard's outline (every courtyard shape, even-odd), and its distance to the outline when outside. A finding when that is more than `overhang_max`, 0.1 mm by default, a chosen value: curves are meshed to 0.02 mm, and a model drawn at the package's largest size takes a little of the courtyard's margin. There is one finding for each library footprint, over all its parts.

The check reads files of the PC it runs on, so it runs only with `libraries.read` set to `yes` ([shared settings](../../project-file.md#shared-settings)), and otherwise reports itself as not run. `berc fp model` also gives the point furthest out.

**Fix.** Fix the model's offset or rotation, or grow the courtyard to the body (IPC-7351: the body plus the courtyard excess).

**References.** IPC-7351B, courtyard excess; `LAY-3`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-23"]`, or for one run with `--set LIB-23.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-23.overhang_max` | 0.1 mm | how far a model may reach out of the courtyard |
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-23` reports on it.

### `lib-23_model_off_courtyard`

<div class="berc-sheet" markdown>
![The test schematic lib-23_model_off_courtyard](../../assets/schematics/lib-23_model_off_courtyard.svg#only-light){ width="1119" }
![The test schematic lib-23_model_off_courtyard](../../assets/schematics/lib-23_model_off_courtyard-dark.svg#only-dark){ width="1119" }
</div>

```text
  warning    LIB-23 #fjh    Fixture:Hdr_Long (J1, J2): 3D model reaches out of the courtyard: hdr_long.step by 1.00 mm
                            part J1, part J2
                            out of the courtyard = hdr_long.step by 1.00 mm (pcb lib-23_model_off_courtyard.kicad_pcb)
                            overhang_max = 0.1 mm (derived LIB-23 default)
                            fix: correct the model's offset or rotation in the library footprint, or grow the courtyard to the body
                            input in1:477309cefaa5d580
```

<!-- berc:generated-end -->

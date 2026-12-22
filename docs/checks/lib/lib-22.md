# `LIB-22` 3D model file missing or unreadable

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on IMP-21, IMP-20 |

**Missing:** libraries of linked boards.

**Data it needs:** graph, layout, libraries.

<!-- berc:facts-end -->

**Looks at.** The shown `(model ...)` entries of the placed footprints in the board file, and the files they name.

**What it catches.** A footprint's `(model ...)` entry whose path leads nowhere: a `${VAR}` that neither the environment, KiCad's `kicad_common.json` nor a stock KiCad sets; an expanded path with no file (a `.wrl` without a `.step` or `.stp` beside it either); or a `.step` or `.stp` file that cannot be read as STEP. A hidden model is left alone, and so is a VRML file that is there: KiCad shows it.

**Why it matters.** KiCad shows such a footprint without a body in the 3D viewer and leaves it out of the STEP export without an error, so a mechanical check against the enclosure misses the part. The cause is usually a model library not installed on this PC, a variable set on one PC only, or a model renamed in the library.

**Example.** A board whose footprints name `${KICAD10_3DMODEL_DIR}/...` on a PC where KiCad's 3D model package is not installed: every stock model is missing, and the STEP export of the board has bare pads.

**How to check.** Resolve the path as KiCad does (`erc_kicad::model3d::resolve`), then read the file (`erc_step::read_file`). A variable of another KiCad version (`KICAD6_3DMODEL_DIR` in an old board) stands for the newest version's, as in KiCad. There is one finding for each unset variable, missing path or broken file, over all its parts.

The check reads files of the PC it runs on, so it runs only with `libraries.read` set to `yes` ([shared settings](../../project-file.md#shared-settings)), and otherwise reports itself as not run. `berc fp model` shows the same for one footprint at a time.

**Fix.** Install or point the variable at the model library, or correct the path in the footprint.

**References.** KiCad documentation, "3D models" in the footprint editor chapter (path variables, `.wrl` and `.step` beside each other).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-22"]`, or for one run with `--set LIB-22.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-22` reports on it.

### `lib-22_missing_model`

<div class="berc-sheet" markdown>
![The test schematic lib-22_missing_model](../../assets/schematics/lib-22_missing_model.svg#only-light){ width="1119" }
![The test schematic lib-22_missing_model](../../assets/schematics/lib-22_missing_model-dark.svg#only-dark){ width="1119" }
</div>

```text
  warning    LIB-22 #6n4    3D models of J1, J2 not found: nothing sets ${NO_SUCH_3DMODEL_DIR} in their path
                            part J1, part J2
                            model = NO_SUCH_3DMODEL_DIR (pcb lib-22_missing_model.kicad_pcb)
                            fix: set the variable in KiCad's Configure Paths, or write the path with one that every PC has
                            input in1:405951fcb327c33d
  warning    LIB-22 #acw    3D model of J3 not found: no file at ${KIPRJMOD}/Fixture.3dshapes/hdr_renamed.step
                            part J3
                            model = ${KIPRJMOD}/Fixture.3dshapes/hdr_renamed.step (pcb lib-22_missing_model.kicad_pcb)
                            fix: install the model library, or correct the path in the library footprint
                            input in1:f332ac8be8704ffa
  warning    LIB-22 #504    3D model of J4 is no readable STEP file: ${KIPRJMOD}/Fixture.3dshapes/not_a_step.step: not a STEP file ruststep can parse: Error while tokenizing STEP input
                            part J4
                            model = ${KIPRJMOD}/Fixture.3dshapes/not_a_step.step (pcb lib-22_missing_model.kicad_pcb)
                            fix: export the model again as STEP
                            input in1:7d8135a7929f791d
```

LIB-22 also fires on the test schematics of other checks: `lib-24_bare_pad`.

<!-- berc:generated-end -->

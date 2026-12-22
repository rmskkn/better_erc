# `LIB-26` 3D model file not in millimetres

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on IMP-20 |

**Missing:** VRML and other non-STEP models are not measured; linked boards.

**Data it needs:** graph, layout, libraries.

<!-- berc:facts-end -->

**Looks at.** The length unit of the STEP files behind the shown 3D models of the placed footprints.

**What it catches.** A STEP file whose length unit is not the millimetre (metres, inches).

**Why it matters.** KiCad and better_erc convert it, so the model is placed right. But some tools do not, and a model in metres meshed with a tolerance meant in millimetres comes out coarse; a library is easier to keep when every file is in one unit.

**Example.** A vendor model exported in inches.

**How to check.** The unit of the file's top-level shape (`erc_step::Model::unit`); `berc fp model` shows it for one footprint. There is one finding for each file, over all its parts.

The check reads files of the PC it runs on, so it runs only with `libraries.read` set to `yes` ([shared settings](../../project-file.md#shared-settings)), and otherwise reports itself as not run.

**Fix.** Export the model again in millimetres.

**References.** ISO 10303-41 (units).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-26"]`, or for one run with `--set LIB-26.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-26` reports on it.

### `lib-26_inch_model`

<div class="berc-sheet" markdown>
![The test schematic lib-26_inch_model](../../assets/schematics/lib-26_inch_model.svg#only-light){ width="1119" }
![The test schematic lib-26_inch_model](../../assets/schematics/lib-26_inch_model-dark.svg#only-dark){ width="1119" }
</div>

```text
  suggestion LIB-26 #pnt    3D model hdr_inch.step of J1, J2 is written in inch, not in millimetres
                            part J1, part J2
                            model = ${KIPRJMOD}/Fixture.3dshapes/hdr_inch.step (pcb lib-26_inch_model.kicad_pcb)
                            fix: export the model again in millimetres
                            input in1:0c1ba670d1cc34a1
```

<!-- berc:generated-end -->

# `LIB-25` 3D model scaled

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-21 |

**Data it needs:** graph, layout.

<!-- berc:facts-end -->

**Looks at.** The board file: the path, scale and visibility of each placed footprint's 3D model entries. The model file itself is not read.

**What it catches.** A shown model entry with a `scale` other than 1 on any axis, one finding per library footprint with all its parts. Hidden models are left out. So is a VRML model (`.wrl`) whose scale converts its unit: KiCad reads VRML in tenths of an inch, so a file drawn in millimetres is right at 0.3937 on all three axes. `unit_tolerance` sets how close to the exact conversion the scale must be.

**Why it matters.** A STEP model is drawn at the package's real size; a scale makes it some other size, so heights and clearances taken from the 3D view or the export are wrong. Scales are left over from VRML models in tenths of an inch or from fitting a near-match model to another package.

**Example.** A model of a 4 mm inductor scaled by 1.25 to stand in for the 5 mm one.

**How to check.** The entry's `scale` in the footprint's 3D model settings. `unit_tolerance` (1 %) is a chosen value, for scales written with few digits. `berc fp model` measures the scaled model against the footprint.

**Fix.** Use a model of the actual package at scale 1.

**References.** None.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-25"]`, or for one run with `--set LIB-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-25.unit_tolerance` | 0.01 ratio | how far a VRML model's scale may be from an exact unit conversion |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-25` reports on it.

### `lib-25_scaled_model`

<div class="berc-sheet" markdown>
![The test schematic lib-25_scaled_model](../../assets/schematics/lib-25_scaled_model.svg#only-light){ width="1103" }
![The test schematic lib-25_scaled_model](../../assets/schematics/lib-25_scaled_model-dark.svg#only-dark){ width="1103" }
</div>

```text
  warning    LIB-25 #bw8    Fixture:Hdr_StepScaled (J1, J2): 3D model scaled, so it is not shown at the size it was drawn: hdr_4mm.step by 1.25 1.25 1.25
                            part J1, part J2
                            scale = hdr_4mm.step by 1.25 1.25 1.25 (pcb lib-25_scaled_model.kicad_pcb)
                            fix: use a model of the actual package at scale 1
                            input in1:527dc70a0c73d75b
  warning    LIB-25 #awb    Fixture:Hdr_VrmlFlattened (J5): 3D model scaled, so it is not shown at the size it was drawn: hdr_5mm.wrl by 0.3937 0.3937 0.5
                            part J5
                            scale = hdr_5mm.wrl by 0.3937 0.3937 0.5 (pcb lib-25_scaled_model.kicad_pcb)
                            fix: use a model of the actual package at scale 1
                            input in1:18c5064550f22fac
  warning    LIB-25 #ztx    Fixture:Hdr_StepVrmlScale (J7): 3D model scaled, so it is not shown at the size it was drawn: hdr_5mm.step by 0.3937 0.3937 0.3937
                            part J7
                            scale = hdr_5mm.step by 0.3937 0.3937 0.3937 (pcb lib-25_scaled_model.kicad_pcb)
                            fix: use a model of the actual package at scale 1
                            input in1:425175947e01bd7e
```

<!-- berc:generated-end -->

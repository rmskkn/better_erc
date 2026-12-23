# `LIB-24` Copper pad with no lead of the 3D model over it

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-12 |

**Missing:** VRML and other non-STEP models are not measured; linked boards.

**Data it needs:** graph, layout, libraries.

<!-- berc:facts-end -->

**Looks at.** The copper pads of each placed footprint in the board file, and its shown 3D models.

**What it catches.** A copper pad on the front (SMD or plated, not a package via) that no lead of the model lies over, seen from below. The leads are the model's lowest 0.2 mm. When the model reaches further than that below the board, a pad with a hole needs a lead below the board, and any other pad needs one within 0.2 mm of the board's surface.

**Why it matters.** The model is the third source of truth beside the datasheet drawing and the footprint. A pad without a lead over it means the model is offset, turned, mirrored or for another package, or the footprint's pads are where the part has none. Either way one of the three is wrong.

**Example.** A SOT-23 model turned by 90° on its footprint: its three leads stand between the pads.

**How to check.** The slice of 0.2 mm is a chosen value. Each triangle of the placed mesh clipped to the slice, projected down and counted on a grid (at most 2000 cells a side, 5 µm cells for a small package) against each pad's copper outline; a pad with no cell under a lead is the finding. Pads of one number count as one, so a footprint for two packages is right when either is covered. Several shown models are taken together. The check says nothing when a shown model is missing, is not a STEP file, or has faces that could not be meshed: the lead may be in what was not read. A body that rests on the board counts as a lead; the share of each pad in `berc fp model --details` tells it apart.

The check reads files of the PC it runs on, so it runs only with `libraries.read` set to `yes` ([shared settings](../../project-file.md#shared-settings)), and otherwise reports itself as not run.

**Fix.** Correct the model's rotation and offset, or the footprint's pads against the datasheet.

**References.** None beyond the package drawing; `TOOL-12`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-24"]`, or for one run with `--set LIB-24.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-24` reports on it.

### `lib-24_bare_pad`

<div class="berc-sheet" markdown>
![The test schematic lib-24_bare_pad](../../assets/schematics/lib-24_bare_pad.svg#only-light){ width="1119" }
![The test schematic lib-24_bare_pad](../../assets/schematics/lib-24_bare_pad-dark.svg#only-dark){ width="1119" }
</div>

```text
  warning    LIB-24 #dzz    Fixture:Hdr_Turned (J1, J2): no lead of the 3D model over pads 1, 2
                            part J1, part J2
                            related: pin J1.1, pin J1.2, pin J2.1, pin J2.2
                            bare pads = 1, 2 (pcb lib-24_bare_pad.kicad_pcb)
                            fix: correct the model's offset or rotation in the library footprint, or its pads against the datasheet
                            input in1:51c58829e9266e7e
  warning    LIB-24 #q69    Fixture:Pins_OneMissing (J4): no lead of the 3D model over pad 2
                            part J4
                            related: pin J4.2
                            bare pads = 2 (pcb lib-24_bare_pad.kicad_pcb)
                            fix: correct the model's offset or rotation in the library footprint, or its pads against the datasheet
                            input in1:3ab72b35e8357d25
```

<!-- berc:generated-end -->

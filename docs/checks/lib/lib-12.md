# `LIB-12` Footprint without a courtyard

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, part classes, layout. **Folds in:** [`LAY-3`](../lay/lay-3.md).

<!-- berc:facts-end -->

**Looks at.** The board file: the graphics of each placed footprint on the courtyard layers.

**What it catches.** A footprint with nothing on the courtyard layers (`F.CrtYd`/`B.CrtYd`), or an outline with a loose end, which does not enclose the part.

**Why it matters.** The courtyard is what keeps parts apart: KiCad's DRC checks overlapping courtyards, and the assembler relies on the spacing for placement nozzles, rework and inspection. A footprint without one never triggers the overlap check, so a part can be placed touching or under its neighbour and nobody notices until assembly. Imported footprints (from vendors' download portals or older libraries) are the usual source.

**Example.** A footprint downloaded for a 5x5 mm inductor has copper and silk but no courtyard; a 0402 capacitor ends up 0.1 mm from the inductor body. DRC is clean, the pick-and-place nozzle hits the inductor.

**How to check.** Each placed footprint of a part needs a shape on at least one courtyard layer. Rectangles, circles and polygons are closed by themselves; every end of a line, arc or curve has to meet an end of another one within `gap_max` (0.02 mm, a chosen value). One finding per library footprint, with all its parts. Not looked at: a footprint that KiCad exempts ("Exempt From Courtyard Requirement"), one without pads, and one that nothing is mounted on, by the rule of `LIB-28`: left out of the BOM or board only (a copper spark gap, a solder jumper), a net tie, a fiducial, a mounting hole, a test point of bare pads, or the pads of a Tag-Connect cable. `LAY-3` checks the size of the courtyard.

**Fix.** Add a closed courtyard per KLC F5.3: 0.25 mm around body and pads by default, 0.15 mm for parts under 1.5 mm, 0.5 mm for connectors, canned capacitors and crystals, 1.0 mm for BGAs.

**References.** KLC F5.3 (courtyard layer requirements); IPC-7351B (courtyard excess); KiCad PCB "Checking footprints" and "Design rules checking".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-12"]`, or for one run with `--set LIB-12.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-12.gap_max` | 0.02 mm | the largest gap between two ends of a courtyard outline that still counts as joined |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-12` reports on it.

### `lib-12_missing_courtyard`

<div class="berc-sheet" markdown>
![The test schematic lib-12_missing_courtyard](../../assets/schematics/lib-12_missing_courtyard.svg#only-light){ width="1371" }
![The test schematic lib-12_missing_courtyard](../../assets/schematics/lib-12_missing_courtyard-dark.svg#only-dark){ width="1371" }
</div>

```text
  suggestion LIB-12 #vp9    Fixture:Header_NoCourtyard (J1): no courtyard, so DRC never reports a part placed over it
                            part J1
                            courtyard = missing (pcb lib-12_missing_courtyard.kicad_pcb)
                            fix: draw a closed courtyard around body and pads in the library (0.25 mm margin by default) and update the board from the library
                            input in1:6dcca5b12b84fc3c
  suggestion LIB-12 #aws    Fixture:Header_OpenCourtyard (J3): the courtyard on F.CrtYd is not closed, so DRC cannot use it
                            part J3
                            courtyard = open (pcb lib-12_missing_courtyard.kicad_pcb)
                            fix: join the ends of the courtyard outline in the library and update the board from the library
                            input in1:ab810bccd819fa44
```

LIB-12 also fires on the test schematics of other checks: `ana-23_kelvin_lines`, `lay-10_large_pad_paste`, `lay-11_tight_small_parts`, `lay-12_solid_pads`, `lay-13_sliver_contacts`, `lay-14_barrier_distance`, `lay-15_mounting_holes`, `lay-16_narrow_supply_tracks`, `lay-17_far_capacitor`, `lay-18_keepouts`, `lay-1_board_out_of_step`, `lay-20_connector_orientation`, `lay-21_no_revision`, `lay-21_revision_shown`, `lay-22_board_edge`, `lay-23_silk_print`, `lay-24_no_stackup`, `lay-24_stackup_stated`, `lay-25_hot_neighbours`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-5_ground_stitching`, `lay-6_hidden_marks`, `lay-7_test_point_names`, `lay-8_fiducials`, `lay-9_no_free_edges`, `lib-11_diode_polarity`, `lib-23_model_off_courtyard`, `lib-31_mount_attribute`, `lib-9_no_marks`, `pas-32_stray_fields`, `test-8_pogo_needles`.

<!-- berc:generated-end -->

# `LIB-28` Footprint with no 3D model shown

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-21 |

**Data it needs:** graph, part classes, layout.

<!-- berc:facts-end -->

**Looks at.** The board file: each placed footprint's pads, attributes and 3D model entries, and the part's class and BOM flag.

**What it catches.** A footprint with copper pads that has no `(model ...)` entry, or only hidden ones. One finding covers all parts of a library footprint. Footprints that carry no body are left out: board-only ones, ones without copper pads (logos, bare holes), footprints or symbols excluded from the BOM (solder jumpers), net ties, fiducials, mounting holes and Tag-Connect footprints, whose pads only a probe cable touches. A test point is left out when it is a bare pad: no plated hole for a pin and no paste to solder a part with. A test point with a soldered loop or pin has a body and is reported.

**Why it matters.** The part is missing from the 3D view and the board's STEP export, so enclosure and height checks pass without it.

**Example.** A connector footprint drawn by hand, without a model.

**How to check.** The footprint's model entries and their `hide`; better_erc: `berc fp model`.

**Fix.** Add a model of the package, or exclude the footprint from the BOM when nothing is mounted on it.

**References.** None.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-28` reports on it.

### `lib-28_no_model_shown`

<div class="berc-sheet" markdown>
![The test schematic lib-28_no_model_shown](../../assets/schematics/lib-28_no_model_shown.svg#only-light){ width="1152" }
![The test schematic lib-28_no_model_shown](../../assets/schematics/lib-28_no_model_shown-dark.svg#only-dark){ width="1152" }
</div>

```text
  suggestion LIB-28 #0qt    Fixture:Hdr_NoModel (J1, J2): no 3D model, so the part is missing from the 3D view and the STEP export
                            part J1, part J2
                            models = no 3D model (pcb lib-28_no_model_shown.kicad_pcb)
                            fix: add a model of the package to the library footprint, or exclude the footprint from the BOM when nothing is mounted on it
                            input in1:4bd40c0b259aa592
  suggestion LIB-28 #7be    Fixture:Hdr_ModelHidden (J4): every 3D model is hidden, so the part is missing from the 3D view and the STEP export
                            part J4
                            models = every 3D model is hidden (pcb lib-28_no_model_shown.kicad_pcb)
                            fix: add a model of the package to the library footprint, or exclude the footprint from the BOM when nothing is mounted on it
                            input in1:39d795fd888a4512
  suggestion LIB-28 #tvf    Fixture:TestPoint_LoopSmd (TP2): no 3D model, so the part is missing from the 3D view and the STEP export
                            part TP2
                            models = no 3D model (pcb lib-28_no_model_shown.kicad_pcb)
                            fix: add a model of the package to the library footprint, or exclude the footprint from the BOM when nothing is mounted on it
                            input in1:90fa876cc606e846
  suggestion LIB-28 #2d9    Fixture:TestPoint_LoopTht (TP3): no 3D model, so the part is missing from the 3D view and the STEP export
                            part TP3
                            models = no 3D model (pcb lib-28_no_model_shown.kicad_pcb)
                            fix: add a model of the package to the library footprint, or exclude the footprint from the BOM when nothing is mounted on it
                            input in1:be13add47221b17f
```

LIB-28 also fires on the test schematics of other checks: `ana-23_kelvin_lines`, `lay-10_large_pad_paste`, `lay-11_tight_small_parts`, `lay-12_solid_pads`, `lay-13_sliver_contacts`, `lay-14_barrier_distance`, `lay-15_mounting_holes`, `lay-16_narrow_supply_tracks`, `lay-17_far_capacitor`, `lay-18_keepouts`, `lay-1_board_out_of_step`, `lay-20_connector_orientation`, `lay-21_no_revision`, `lay-21_revision_shown`, `lay-22_board_edge`, `lay-23_silk_print`, `lay-24_no_stackup`, `lay-24_stackup_stated`, `lay-25_hot_neighbours`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-5_ground_stitching`, `lay-6_hidden_marks`, `lay-7_test_point_names`, `lay-8_fiducials`, `lay-9_no_free_edges`, `lib-11_diode_polarity`, `lib-12_missing_courtyard`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-20_board_footprint`, `lib-31_mount_attribute`, `lib-8_chip_pads`, `lib-9_no_marks`, `pas-32_stray_fields`, `test-8_pogo_needles`.

<!-- berc:generated-end -->

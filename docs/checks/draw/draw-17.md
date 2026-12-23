# `DRAW-17` Drawing not centred on the sheet

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the paper size and the boxes of the circuit's items.

A drawing in a corner leaves the reader looking for it. Measured like `DRAW-16`, on the circuit without the note boxes: its bounding box centre more than 10 % of the usable width or height from the centre of the area above the title block.

A circuit may also use the room beside the title block, which moves its centre down. Any height between the centre of the area above the title block and the centre of the whole frame counts as centred. The frame settings are those of `DRAW-16`.

The default of `off_max` (0.1) is a chosen value, not taken from a standard.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-17"]`, or for one run with `--set DRAW-17.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-17.off_max` | 0.1 | farthest the circuit's centre may be off the sheet's, as a share of the width or height above the title block |
| `drawing.frame.margin` | 12 mm | from the edge of the paper to the inner line of the frame, KiCad's default drawing sheet by default |
| `drawing.frame.title_width` | 108 mm | width of the title block in the bottom right corner of the frame |
| `drawing.frame.title_height` | 32 mm | height of the title block in the bottom right corner of the frame |
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-17` reports on it.

### `draw-17_off_centre`

<div class="berc-sheet" markdown>
![The test schematic draw-17_off_centre](../../assets/schematics/draw-17_off_centre.svg#only-light){ width="1629" }
![The test schematic draw-17_off_centre](../../assets/schematics/draw-17_off_centre-dark.svg#only-dark){ width="1629" }
</div>

```text
  suggestion DRAW-17 #244   the circuit's centre at x 96.47 y 71.12 is 52.03 mm left of and 17.88 mm above the centre of the A4 sheet
                            sheet /Corner/
                            fix: move the circuit to the middle of the sheet
```

DRAW-17 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-10_label_column`, `draw-11_vertical_label`, `draw-13_sheet_pin_sides`, `draw-14_two_connectors`, `draw-15_distant_decoupling`, `draw-18_dense_sheet`, `draw-1_ground_direction`, `draw-21_paper_sizes`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-25_sheet_names`, `draw-27_hand_set_colour`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-31_headings`, `draw-31_no_headings`, `draw-31_same_circuit`, `draw-32_free_text`, `draw-34_label_side_gap`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_near_miss`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-36_turned_parts`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-41_test_points`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_left_of_heading`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-48_block_notes`, `draw-49_placeholders`, `draw-4_t_without_junction`, `draw-51_block_names`, `draw-52_label_islands`, `draw-53_label_share`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`.

<!-- berc:generated-end -->

# `DRAW-19` Title block without a title, revision or date, or with a text variable that does not resolve

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The title block of each sheet file, and the text variables of the KiCad project file.

A printed page is read alone: without a title and revision nobody knows what it shows. A text variable that does not resolve is printed as its raw reference, `${NAME}`.

The check replaces the text variables as KiCad does: the project's own, and those of the block itself such as `${REVISION}` or `${COMMENT1}`. A title, revision or date that is empty after that is reported, so a variable defined as an empty text counts as missing. Each sheet file gets one finding.

A variable is reported when neither KiCad nor the project defines it, in any text of the title block, company and comments included. Variables KiCad fills in itself, such as `${SHEETNAME}`, `${CURRENT_DATE}` or `${VCSHASH}`, always resolve. Without a `.kicad_pro` beside the schematic, variables are not judged. A variable given only on the command line (`kicad-cli --define-var`) is reported too: define it in the project with a placeholder text, which the command line then replaces.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-19` reports on it.

### `draw-19_title_blocks`

<div class="berc-sheet" markdown>
![The test schematic draw-19_title_blocks](../../assets/schematics/draw-19_title_blocks.svg#only-light){ width="1545" }
![The test schematic draw-19_title_blocks](../../assets/schematics/draw-19_title_blocks-dark.svg#only-dark){ width="1545" }
</div>

```text
  suggestion DRAW-19 #gw4   the title block has no revision
                            sheet /Blank variable/
                            fix: fill in the title block in the page settings
  suggestion DRAW-19 #bf6   the title block prints ${PRODCUT} as written: the project defines no such text variable
                            sheet /Misspelt variable/
                            fix: correct the variable's name, or define it in the project settings
  suggestion DRAW-19 #vg7   the title block has no date
                            sheet /No date/
                            fix: fill in the title block in the page settings
  suggestion DRAW-19 #9hr   the title block has no title, no revision and no date
                            sheet /No title block/
                            fix: fill in the title block in the page settings
```

DRAW-19 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-10_label_column`, `draw-11_vertical_label`, `draw-12_right_to_left`, `draw-13_sheet_pin_sides`, `draw-14_connector_inside`, `draw-14_two_connectors`, `draw-15_distant_decoupling`, `draw-16_fill_and_frame`, `draw-17_off_centre`, `draw-18_dense_sheet`, `draw-1_ground_direction`, `draw-20_mixed_revisions`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-27_hand_set_colour`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-31_headings`, `draw-31_no_headings`, `draw-31_same_circuit`, `draw-32_free_text`, `draw-33_typed_tables`, `draw-34_label_side_gap`, `draw-34_power_row`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_loop_and_stub_labels`, `draw-36_near_miss`, `draw-36_neighbour_rows`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-36_turned_parts`, `draw-36_unrealisable`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-39_bundle_as_labels`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-41_test_points`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_left_of_heading`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-48_block_notes`, `draw-49_placeholders`, `draw-4_t_without_junction`, `draw-50_note_references`, `draw-51_block_names`, `draw-52_label_islands`, `draw-53_label_share`, `draw-54_scattered_parts`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-58_labels_between_blocks`, `draw-59_bus_breakout_labels`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`.

<!-- berc:generated-end -->

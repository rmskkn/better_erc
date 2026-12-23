# `DRAW-16` Drawing fills too little of the sheet (paper too big for it) or runs into the frame or the title block

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-26 |

**Data it needs:** drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (geometry): the paper size and the boxes of the items on it.

**What it catches.** A circuit covering under about 30 % of the usable area inside the frame, or any item outside the frame or over the title block.

**Why it matters.** A small drawing on a big sheet prints small; one under the title block loses parts in print.

**How to check.** The fill is measured on the circuit alone: symbols, wires, labels, section headings and Spec notes, without note boxes, tables and free text, which are often parked in a column and would make a cramped circuit look like a full sheet. The frame and title block test takes every item.

The frame and the title block are those of KiCad's default drawing sheet: 12 mm from the paper's edge to the inner line of the frame, a title block of 108 mm by 32 mm in the bottom right corner. A project with a drawing sheet of its own sets `drawing.frame.margin`, `drawing.frame.title_width` and `drawing.frame.title_height`; the drawing sheet file is not read. A Spec note is a text box in a group with a section heading or with the word `Spec`, or one whose text starts with it. Graphic lines and shapes are not tested, since a logo or a hand-drawn frame belongs there. A sheet without a symbol or a sheet symbol has no fill to judge, and a paper of unknown size is skipped.

The default of `fill_min` (0.3) is a chosen value, not taken from a standard.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DRAW-16"]`, or for one run with `--set DRAW-16.NAME=VALUE`. A name that starts with `drawing.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `DRAW-16.fill_min` | 0.3 | smallest share of the area inside the frame that the box around the circuit may cover |
| `drawing.frame.margin` | 12 mm | from the edge of the paper to the inner line of the frame, KiCad's default drawing sheet by default |
| `drawing.frame.title_width` | 108 mm | width of the title block in the bottom right corner of the frame |
| `drawing.frame.title_height` | 32 mm | height of the title block in the bottom right corner of the frame |
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DRAW-16` reports on it.

### `draw-16_fill_and_frame`

<div class="berc-sheet" markdown>
![The test schematic draw-16_fill_and_frame](../../assets/schematics/draw-16_fill_and_frame.svg#only-light){ width="1629" }
![The test schematic draw-16_fill_and_frame](../../assets/schematics/draw-16_fill_and_frame-dark.svg#only-dark){ width="1629" }
</div>

```text
  suggestion DRAW-16 #xbv   into the frame: R6 body, wire of R5.1, wire of R5.1 and 2 more
                            sheet /Frame/, item frame
                            fix: move it inside the frame, or take a larger paper
  suggestion DRAW-16 #344   into the title block: wire of R7.2, wire of R7.2
                            sheet /Title/, item title block
                            fix: move it clear of the title block, or take a larger paper
  suggestion DRAW-16 #d51   the circuit covers 3 % of the A4 sheet inside its frame, less than 30 %: 50.18 mm by 30.48 mm
                            sheet /Small/
                            fix: take a smaller paper, or give the circuit more room
```

DRAW-16 also fires on the test schematics of other checks: `draw-10_bent_wire`, `draw-10_label_column`, `draw-13_sheet_pin_sides`, `draw-14_two_connectors`, `draw-15_distant_decoupling`, `draw-18_dense_sheet`, `draw-1_ground_direction`, `draw-21_paper_sizes`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-25_sheet_names`, `draw-27_hand_set_colour`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-31_headings`, `draw-31_no_headings`, `draw-31_same_circuit`, `draw-32_free_text`, `draw-34_label_side_gap`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_near_miss`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-36_turned_parts`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-41_test_points`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_left_of_heading`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-48_block_notes`, `draw-49_placeholders`, `draw-4_t_without_junction`, `draw-51_block_names`, `draw-52_label_islands`, `draw-53_label_share`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-57_repeated_circuit`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`.

<!-- berc:generated-end -->

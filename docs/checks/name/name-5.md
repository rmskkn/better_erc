# `NAME-5` Gaps in designator series on rev A or standalone

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | easy, depends on netlist |

**Missing:** the project setting for later revisions (`CFG-2`).

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** Reference designators.

**What it catches.** Gaps in the numbering of a designator series (R1-R12, R14-R20: no R13) on a first revision or a board that is not part of a family.

**Why it matters.** On a first revision a gap usually means a deleted part, and sometimes a part deleted by mistake; it also makes the BOM look incomplete to the assembler, who asks. On later revisions gaps are normal and wanted: re-annotating would renumber parts and break every document that refers to them.

**Example.** A rev A board whose resistors run R1-R40 with R17 missing: a pull-up was deleted while moving a block and never placed again.

**How to check.** Per prefix and per sheet block (`NAME-6`), list missing numbers; only on rev A or when the project says so.

**Fix.** Re-annotate before the first release; afterwards keep gaps and document removals in the change list.

**References.** KiCad Eeschema "Annotation tool"; Wikipedia, Reference designator.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-5` reports on it.

### `name-5_designator_gaps`

<div class="berc-sheet" markdown>
![The test schematic name-5_designator_gaps](../../assets/schematics/name-5_designator_gaps.svg#only-light){ width="2075" }
![The test schematic name-5_designator_gaps](../../assets/schematics/name-5_designator_gaps-dark.svg#only-dark){ width="2075" }
</div>

```text
  suggestion NAME-5 #eny    R1-R5: R3 missing
                            part R2, part R4
                            related: part R1, part R5
                            revision = A (sch name-5_designator_gaps.kicad_sch)
                            fix: re-annotate before the first release; afterwards keep gaps and note removals in the change list
```

NAME-5 also fires on the test schematics of other checks: `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-9_capacitive_loads`, `bat-2_thermistor_pins`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `clk-1_usb_can_without_crystal`, `dbg-19_target_voltage`, `draw-40_part_placement`, `draw-52_label_islands`, `draw-57_cells_in_a_row`, `draw-7_wire_through_body`, `drv-14_fan_connector`, `eth-5_bob_smith`, `gnd-1_split_grounds`, `i2c-16_reserved_address`, `i2c-21_bus_capacitance`, `i2c-2_multiple_pull_ups`, `i2c-6_coarse_connectors`, `logic-7_fan_tach`, `lvl-4_translator_pull_ups`, `mem-8_ddr_zq`, `mux-2_pin_lacks_function`, `name-12_designators`, `name-6_per_sheet_designators`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-16_soft_start_and_timing`, `rail-22_inductor_values`, `rail-5_zener_shunt`, `rail-7_feedback_dividers`, `rate-13_diode_ratings`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-7_can_lines_crossed`, `ser-9_rs485_termination`, `short-4_low_resistance`, `short-5_fixture_short`, `usb-13_vbus_sense`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `wire-12_two_scopes`, `wire-16_bus_members`, `wire-4_sheet_pins`.

<!-- berc:generated-end -->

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

NAME-5 also fires on the test schematics of other checks: `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-7_gauge_sense_leg`, `bkf-10_translator_pull_ups`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-4_live_output`, `boot-11_late_straps`, `boot-8_waiting_hubs`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-9_heavy_crystal`, `conn-11_contact_current`, `conn-20_floating_frames`, `dbg-13_card_without_warning`, `dbg-19_target_voltage`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dec-6_bulk_capacitance`, `dec-9_bead_current`, `draw-18_dense_sheet`, `draw-40_part_placement`, `draw-52_label_islands`, `draw-57_cells_in_a_row`, `draw-7_wire_through_body`, `drv-14_fan_connector`, `drv-15_no_dead_time`, `drv-16_bootstrap`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-2_rgmii_delay`, `eth-5_bob_smith`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `hs-14_source_side`, `i2c-16_reserved_address`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-2_multiple_pull_ups`, `i2c-6_coarse_connectors`, `io-18_button_debounce`, `io-9_bootloader_outputs`, `leak-5_battery_leds`, `logic-4_total_current`, `logic-6_pin_currents`, `logic-7_fan_tach`, `lvl-11_loaded_shifters`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-8_shifted_ground`, `mem-12_card_power`, `mem-6_emmc_supply_and_reset`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-2_pin_lacks_function`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-12_designators`, `name-6_per_sheet_designators`, `name-8_moving_rails`, `pas-13_output_capacitors`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-5_unclamped_inputs`, `pin-7_fuse_load`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-13_disabled_boost`, `rail-16_soft_start_and_timing`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-24_open_enables`, `rail-26_slow_rectifiers`, `rail-3_wrong_voltage_names`, `rail-5_zener_shunt`, `rail-6_current_limit`, `rail-7_feedback_dividers`, `rate-13_diode_ratings`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-25_ripple_current`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_shunt_power`, `rf-8_dc_feeds`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-7_can_lines_crossed`, `ser-9_rs485_termination`, `short-4_low_resistance`, `short-5_fixture_short`, `test-3_harness_pins`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `wire-12_two_scopes`, `wire-16_bus_members`, `wire-4_sheet_pins`.

<!-- berc:generated-end -->

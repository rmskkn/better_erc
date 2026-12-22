# `TEST-4` Power rail or ground without a test point

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-5` |

**Data it needs:** graph, part classes, rails, values.

<!-- berc:facts-end -->

**Looks at.** Rails and grounds (`NET-5`), test points.

**What it catches.** A power rail, or a ground net, with no test point.

**Why it matters.** The first bring-up step is measuring every rail; on a dense board the only other places to touch are capacitor ends the size of a grain of sand. A ground test point next to the rail ones (or a loop for the scope clip) is just as important: it makes the measurement possible with one hand. Production test measures rails on every unit.

**Example.** A board has a TLV70233 (3.3 V) fitted as its "1.8 V" LDO. With a test point on `+1V8` the wrong voltage is one probe touch away, not a search for a capacitor pad.

**How to check.** For each rail and ground of the power structure, look for a test point on the net (or on a net joined to it by a 0 Ω); report those without. A regulator's bootstrap node (`5V0_BST`, a net on a `CBOOT` or `BST` pin) is no rail and needs no test point.

**Fix.** A test point per rail and at least one ground pad (or a ground loop) per board area.

**References.** PCBCart TP.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-4` reports on it.

### `test-4_bootstrap_nodes`

<div class="berc-sheet" markdown>
![The test schematic test-4_bootstrap_nodes](../../assets/schematics/test-4_bootstrap_nodes.svg#only-light){ width="873" }
![The test schematic test-4_bootstrap_nodes](../../assets/schematics/test-4_bootstrap_nodes-dark.svg#only-dark){ width="873" }
</div>

```text
  suggestion TEST-4 #d8y    rail +12V has no test point
                            net +12V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t0h    rail /+3V3_DCDC has no test point
                            net /+3V3_DCDC
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #rkb    rail /+5V0_DCDC has no test point
                            net /+5V0_DCDC
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #x3c    ground GND has no test point
                            net GND
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
```

### `test-4_rail_test_points`

<div class="berc-sheet" markdown>
![The test schematic test-4_rail_test_points](../../assets/schematics/test-4_rail_test_points.svg#only-light){ width="2313" }
![The test schematic test-4_rail_test_points](../../assets/schematics/test-4_rail_test_points-dark.svg#only-dark){ width="2313" }
</div>

```text
  suggestion TEST-4 #jbn    rail +5V has no test point
                            net +5V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #k1s    ground GNDA has no test point
                            net GNDA
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
```

TEST-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-17_ratiometric_sensors`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-21_dc_return`, `ana-22_bias_divider_caps`, `ana-26_switch_supply`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `bom-4_placement`, `bom-4_resistor_arrays`, `bom-8_led_polarity`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `clk-10_crystal_frequency`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-18_clock_fan_out`, `clk-1_usb_can_without_crystal`, `clk-3_crystal_case_pads`, `clk-5_internal_pull`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `conn-10_few_grounds`, `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `conn-14_ffc_same_side`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-2_gpio_protection`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dbg-10_crowded_rail`, `dbg-11_uart_spi_resistors`, `dbg-14_uart_console`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-4_power_leds`, `dbg-7_enable_pulls`, `dbg-7_internal_pull`, `dbg-8_open_drain_pull_ups`, `dec-10_unsourced_bypass`, `dec-11_decade_apart`, `dec-12_reversed_polarized`, `dec-13_set_resistors`, `dec-1_no_decoupling`, `dec-3_stm32_vcap`, `dec-4_ferrite_beads`, `dec-5_filter_capacitors`, `dec-7_caps_per_pin`, `dec-7_regulator_caps`, `dec-8_source_side_caps`, `draw-11_vertical_label`, `draw-12_right_to_left`, `draw-19_title_blocks`, `draw-1_ground_direction`, `draw-20_mixed_revisions`, `draw-21_paper_sizes`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-25_sheet_names`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-32_free_text`, `draw-34_label_side_gap`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_loop_and_stub_labels`, `draw-36_near_miss`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-4_t_without_junction`, `draw-52_label_islands`, `draw-54_scattered_parts`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-59_bus_breakout_labels`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`, `drv-10_gate_rating`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-14_fan_connector`, `drv-14_fan_header`, `drv-14_inductive_loads`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `drv-1_gate_threshold`, `drv-20_on_resistance`, `drv-2_high_side_gates`, `drv-5_bleed_load`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-7_half_bridge_snubber`, `drv-9_relay_flyback`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-5_bob_smith`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `gnd-1_split_grounds`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `gnd-7_chassis_ground`, `gnd-7_two_bonds`, `hs-10_pair_polarity`, `hs-12_lane_directions`, `hs-15_mipi_lane_parts`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-9_choke_on_lanes`, `i2c-10_non_equal_pull_ups`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-21_bus_capacitance`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `io-10_connector_inputs`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-14_floating_straps`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_adc_alternate_unlabeled`, `io-16_high_rail_divider`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-17_pull_window`, `io-1_drive_sources`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-6_touch_inputs`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_series_pull`, `io-8_switched_pull`, `leak-1_rail_dividers`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-19_hidden_pins`, `lib-31_mount_attribute`, `lib-4_pin_types`, `lib-5_pin_counts`, `lib-7_hidden_reset_function`, `logic-3_fan_out`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `logic-8_polarity`, `lvl-10_high_output_levels`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-2_low_output_levels`, `lvl-4_translator_pull_ups`, `lvl-7_several_rails`, `lvl-9_gate_reference`, `mem-10_ddr_reset_cke`, `mem-11_eeprom_write_protect`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-4_flash_control_pins`, `mem-8_ddr_zq`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-6_analog_on_digital_pin`, `name-11_negative_rail_names`, `name-12_designators`, `name-13_power_net_form`, `name-1_inverted_signal_styles`, `name-3_unnamed_voltage`, `name-5_designator_gaps`, `name-6_child_mcu`, `name-6_child_power`, `name-6_per_sheet_designators`, `name-7_no_strict_power_names`, `pin-12_joined_sources`, `pin-15_fuse_voltage`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_unfiltered_inputs`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-16_soft_start_and_timing`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_module_schematic`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-22_inductor_values`, `rail-24_open_enables`, `rail-25_low_input`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-5_diode_feed`, `rail-5_unsourced_rail`, `rail-5_zener_shunt`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rate-10_led_current`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-13_diode_ratings`, `rate-1_capacitor_voltage`, `rate-22_zener_power`, `rate-24_led_reverse_voltage`, `rate-2_resistor_power`, `rate-4_mosfet_vds`, `rate-9_resistor_voltage`, `seq-2_enable_loops`, `seq-5_bleeder`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-10_clamped_rails`, `short-11_output_conflict`, `short-12_pair_halves_tied`, `short-1_shunted_parts`, `short-2_name_collision`, `short-3_fitted_options`, `short-4_low_resistance`, `short-5_fixture_short`, `short-5_supply_pins_swapped`, `short-6_io_tied_to_rail`, `short-6_logic_driven_names`, `short-6_sense_nets`, `short-7_shorted_ios`, `short-9_forward_diodes`, `test-1_unconnected_pins`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `test-8_pogo_needles`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-13_vbus_sense`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-12_two_scopes`, `wire-13_output_to_nowhere`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`, `wire-15_ambiguous_joins`, `wire-16_bus_members`, `wire-17_silenced_rules`, `wire-18_two_names`, `wire-1_bus_member_named_deeper`, `wire-1_bus_member_named_on_root`, `wire-1_single_pin_nets`, `wire-2_similar_names`, `wire-3_dangling_labels`, `wire-4_sheet_pins`, `wire-5_signal_named_like_rail`, `wire-6_global_on_one_sheet`, `wire-7_flag_on_wired_pin`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

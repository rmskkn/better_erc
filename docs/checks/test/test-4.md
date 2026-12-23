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

### `test-4_forty_rails`

<div class="berc-sheet" markdown>
![The test schematic test-4_forty_rails](../../assets/schematics/test-4_forty_rails.svg#only-light){ width="4712" }
![The test schematic test-4_forty_rails](../../assets/schematics/test-4_forty_rails-dark.svg#only-dark){ width="4712" }
</div>

```text
  suggestion TEST-4 #fgx    rail +12V has no test point
                            net +12V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #8gz    rail +1V8_CORE has no test point
                            net +1V8_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #8ye    rail +1V8_IO has no test point
                            net +1V8_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #7dg    rail +1V8_MEM has no test point
                            net +1V8_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #wqs    rail +1V8_PLL has no test point
                            net +1V8_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #qsk    rail +1V8_RF has no test point
                            net +1V8_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #5nn    rail +1V8_SENS has no test point
                            net +1V8_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #1y9    rail +20V has no test point
                            net +20V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #mat    rail +3V3 has no test point
                            net +3V3
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #a02    rail +3V3_AUX has no test point
                            net +3V3_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #vgf    rail +3V3_CORE has no test point
                            net +3V3_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #we9    rail +3V3_IO has no test point
                            net +3V3_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #32b    rail +3V3_MEM has no test point
                            net +3V3_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #2dp    rail +3V3_PLL has no test point
                            net +3V3_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #ctx    rail +3V3_RF has no test point
                            net +3V3_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #s35    rail +3V3_SENS has no test point
                            net +3V3_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t59    rail +4V5_AUX has no test point
                            net +4V5_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #d63    rail +4V5_CORE has no test point
                            net +4V5_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #v3j    rail +4V5_IO has no test point
                            net +4V5_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #t1r    rail +4V5_MEM has no test point
                            net +4V5_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #d5e    rail +4V5_PLL has no test point
                            net +4V5_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #19z    rail +4V5_RF has no test point
                            net +4V5_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #khq    rail +4V5_SENS has no test point
                            net +4V5_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #m79    rail +5V has no test point
                            net +5V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #edr    rail +5V_AUX has no test point
                            net +5V_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #wtq    rail +5V_CORE has no test point
                            net +5V_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #nma    rail +5V_IO has no test point
                            net +5V_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #p9k    rail +5V_MEM has no test point
                            net +5V_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #0fw    rail +5V_PLL has no test point
                            net +5V_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #841    rail +5V_RF has no test point
                            net +5V_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #2mb    rail +5V_SENS has no test point
                            net +5V_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #p34    rail +7V has no test point
                            net +7V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #nxe    rail +8V_AUX has no test point
                            net +8V_AUX
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #mjx    rail +8V_CORE has no test point
                            net +8V_CORE
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #pg4    rail +8V_IO has no test point
                            net +8V_IO
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #773    rail +8V_MEM has no test point
                            net +8V_MEM
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #ab3    rail +8V_PLL has no test point
                            net +8V_PLL
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #yk7    rail +8V_RF has no test point
                            net +8V_RF
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #hd9    rail +8V_SENS has no test point
                            net +8V_SENS
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #jc3    rail +9V has no test point
                            net +9V
                            fix: a test point per rail and at least one ground pad (or a ground loop) per board area
  suggestion TEST-4 #rqw    ground GND has no test point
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

TEST-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-17_ratiometric_sensors`, `ana-18_cable_filters`, `ana-19_dac_load`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-21_dc_return`, `ana-22_bias_divider_caps`, `ana-23_kelvin_lines`, `ana-26_switch_supply`, `ana-2_clock_beside_analog`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-7_gauge_sense_leg`, `bkf-10_translator_pull_ups`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-15_lifecycle`, `bom-16_precision_tolerance`, `bom-19_odd_one_out`, `bom-23_order_codes_differ`, `bom-2_second_ratings`, `bom-4_placement`, `bom-4_resistor_arrays`, `bom-8_led_polarity`, `boot-10_fpga_configuration_pins`, `boot-11_late_straps`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `clk-10_crystal_frequency`, `clk-11_low_speed_crystal`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-17_watchdog_wired_hard`, `clk-18_clock_fan_out`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-2_load_capacitors`, `clk-3_crystal_case_pads`, `clk-4_crystal_pin_loads`, `clk-5_internal_pull`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `clk-9_heavy_crystal`, `conn-10_few_grounds`, `conn-11_contact_current`, `conn-12_connector_voltage`, `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `conn-14_ffc_same_side`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-20_floating_frames`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `conn-5_ground_per_pair`, `conn-6_spare_contacts`, `conn-7_turned_plugs`, `conn-8_micro_hdmi_pinout`, `conn-9_two_way_on_logic`, `dbg-10_crowded_rail`, `dbg-11_uart_spi_resistors`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-15_builds`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-23_spare_gpios`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-4_power_leds`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-7_internal_pull`, `dbg-8_open_drain_pull_ups`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-11_decade_apart`, `dec-12_reversed_polarized`, `dec-13_set_resistors`, `dec-1_no_decoupling`, `dec-2_too_little_on_a_rail`, `dec-3_stm32_vcap`, `dec-4_ferrite_beads`, `dec-5_filter_capacitors`, `dec-6_bulk_capacitance`, `dec-7_caps_per_pin`, `dec-7_caps_per_sheet`, `dec-7_regulator_caps`, `dec-8_source_side_caps`, `dec-9_bead_current`, `draw-10_bent_wire`, `draw-11_vertical_label`, `draw-12_right_to_left`, `draw-14_connector_inside`, `draw-14_two_connectors`, `draw-15_distant_decoupling`, `draw-19_title_blocks`, `draw-1_ground_direction`, `draw-20_mixed_revisions`, `draw-21_paper_sizes`, `draw-22_hidden_reference`, `draw-23_dnp_text`, `draw-24_small_text`, `draw-25_sheet_names`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-28_label_off_wire`, `draw-29_pin_on_pin`, `draw-2_supply_direction`, `draw-30_symbols_per_pin_group`, `draw-31_headings`, `draw-31_no_headings`, `draw-31_same_circuit`, `draw-32_free_text`, `draw-34_label_side_gap`, `draw-34_too_close`, `draw-35_small_part_horizontal`, `draw-36_loop_and_stub_labels`, `draw-36_near_miss`, `draw-36_port_section`, `draw-36_section_ladder`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_drops_crowd_each_other`, `draw-40_lined_up`, `draw-40_part_placement`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-41_pin_lead`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_left_of_heading`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-4_t_without_junction`, `draw-52_label_islands`, `draw-54_scattered_parts`, `draw-56_whole_part`, `draw-56_wire_would_do`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-59_bus_breakout_labels`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `draw-9_text_overlap`, `drv-10_gate_rating`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-14_fan_connector`, `drv-14_fan_header`, `drv-14_inductive_loads`, `drv-15_no_dead_time`, `drv-16_bootstrap`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `drv-19_gate_resistor`, `drv-1_gate_threshold`, `drv-20_on_resistance`, `drv-21_gate_near_threshold`, `drv-2_high_side_gates`, `drv-3_pwm_gate`, `drv-4_charge_pump_gates`, `drv-5_bleed_load`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `drv-9_relay_flyback`, `err-1_errata_in_the_circuit`, `eth-10_powered_device`, `eth-11_series_resistors`, `eth-12_reset_before_clock`, `eth-13_magnetics_ratings`, `eth-14_strap_dividers`, `eth-1_centre_taps`, `eth-2_rgmii_delay`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-5_bob_smith`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `eth-8_pair_order`, `eth-9_phy_crystal_tolerance`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `gnd-6_barrier_ratings`, `gnd-7_chassis_ground`, `gnd-7_two_bonds`, `hs-10_pair_polarity`, `hs-11_sideband`, `hs-12_lane_directions`, `hs-13_source_side`, `hs-14_source_side`, `hs-15_mipi_lane_parts`, `hs-16_clock_outputs`, `hs-1_coupling_capacitors`, `hs-2_exchanged_lanes`, `hs-3_buffered_clock`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `hs-9_choke_on_lanes`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `io-10_connector_inputs`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-13_pulled_into_reset`, `io-14_floating_straps`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_adc_alternate_unlabeled`, `io-16_high_rail_divider`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-17_pull_window`, `io-18_button_debounce`, `io-1_drive_sources`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-6_touch_inputs`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_series_pull`, `io-8_switched_pull`, `io-9_bootloader_outputs`, `lay-12_solid_pads`, `lay-14_barrier_distance`, `lay-15_mounting_holes`, `lay-16_narrow_supply_tracks`, `lay-17_far_capacitor`, `lay-18_keepouts`, `lay-1_board_out_of_step`, `lay-22_board_edge`, `lay-24_no_stackup`, `lay-24_stackup_stated`, `lay-25_hot_neighbours`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-5_ground_stitching`, `leak-1_rail_dividers`, `leak-2_pins_into_other_domains`, `leak-3_spare_pins`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-6_pulls_in_sleep`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-2_standard_pinouts`, `lib-31_mount_attribute`, `lib-4_pin_types`, `lib-5_pin_counts`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-4_total_current`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `logic-8_polarity`, `lvl-10_high_output_levels`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-1_foreign_pull_ups`, `lvl-2_low_output_levels`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `lvl-9_gate_reference`, `mem-10_ddr_reset_cke`, `mem-11_eeprom_write_protect`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-2_byte_lanes`, `mem-3_clk_and_detect_pulls`, `mem-4_flash_control_pins`, `mem-5_card_detect_switch`, `mem-6_emmc_supply_and_reset`, `mem-7_uhs_on_fixed_supply`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-6_analog_on_digital_pin`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-11_negative_rail_names`, `name-12_designators`, `name-13_power_net_form`, `name-1_inverted_signal_styles`, `name-3_unnamed_voltage`, `name-5_designator_gaps`, `name-6_child_mcu`, `name-6_child_power`, `name-6_per_sheet_designators`, `name-7_no_strict_power_names`, `name-8_moving_rails`, `pas-10_hold_capacitors`, `pas-11_class_3_capacitors`, `pas-12_snubbers`, `pas-13_output_capacitors`, `pas-14_cold_electrolytics`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-18_resistors_in_sulfur`, `pas-19_resistor_ahead_of_clamp`, `pas-1_datasheet_kind`, `pas-20_commercial_passives`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-28_ntc_self_heating`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-36_choke_for_a_slow_bus`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`, `pas-7_signal_capacitors`, `pas-8_vibration`, `pas-9_singing_capacitors`, `pin-10_polyfuse_hold`, `pin-11_fuse_above_contacts`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-15_fuse_voltage`, `pin-16_sagging_inputs`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-3_series_parts`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-16_soft_start_and_timing`, `rail-16_soft_start_maximum`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_module_schematic`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_diode_feed`, `rail-5_unsourced_rail`, `rail-5_zener_shunt`, `rail-6_current_limit`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-10_led_current`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-13_diode_ratings`, `rate-14_signal_clamps`, `rate-16_dc_bias`, `rate-17_tantalum_and_electrolytic`, `rate-18_load_current`, `rate-19_pd_vbus_ratings`, `rate-1_capacitor_voltage`, `rate-20_termination_fault`, `rate-21_regulator_heat`, `rate-22_zener_power`, `rate-23_optocoupler_drive`, `rate-24_led_reverse_voltage`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-2_resistor_power`, `rate-30_film_slew`, `rate-31_series_capacitors`, `rate-3_shunt_power`, `rate-4_mosfet_vds`, `rate-5_mosfet_heat`, `rate-6_regulator_current`, `rate-7_led_brightness`, `rate-8_temperature_ranges`, `rate-9_resistor_voltage`, `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-6_radio_crystal_tolerance`, `rf-7_module_antenna`, `rf-8_dc_feeds`, `rf-9_open_ports`, `seq-2_enable_loops`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-5_bleeder`, `seq-6_hard_turn_on`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-21_modem_lines`, `ser-22_parasitic_power`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-2_chip_select_grounded`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-10_clamped_rails`, `short-11_output_conflict`, `short-12_pair_halves_tied`, `short-1_shunted_parts`, `short-2_name_collision`, `short-3_fitted_options`, `short-4_low_resistance`, `short-5_fixture_short`, `short-5_supply_pins_swapped`, `short-6_io_tied_to_rail`, `short-6_logic_driven_names`, `short-6_sense_nets`, `short-7_shorted_ios`, `short-8_ahead_of_the_fuse`, `short-9_forward_diodes`, `test-1_unconnected_pins`, `test-3_harness_pins`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `test-8_pogo_needles`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-12_battery_devices`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-12_two_scopes`, `wire-13_output_to_nowhere`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`, `wire-15_ambiguous_joins`, `wire-16_bus_members`, `wire-17_silenced_rules`, `wire-18_two_names`, `wire-1_bus_member_named_deeper`, `wire-1_bus_member_named_on_root`, `wire-1_single_pin_nets`, `wire-1_unlabelled_bus_apart`, `wire-2_similar_names`, `wire-3_dangling_labels`, `wire-4_sheet_pins`, `wire-5_signal_named_like_rail`, `wire-5_stacked_pin`, `wire-6_global_on_one_sheet`, `wire-7_flag_on_wired_pin`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

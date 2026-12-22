# `DEC-1` No decoupling capacitors on power nets

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Power rails, capacitors to ground.

**What it catches.** A power rail that feeds IC power pins and has no capacitor from it to a ground anywhere on the board.

**Why it matters.** A digital IC draws its current in spikes at every clock edge; the trace and plane inductance between it and the regulator cannot deliver them, so the local supply dips and rings. Without a capacitor at the pins the part sees that noise as logic errors, PLL jitter, ADC noise or brown-out resets, and the rail radiates. A rail with *no* capacitor at all is nearly always an omission: a sheet copied without its passives, or caps placed on the wrong net name.

**Example.** A sub-sheet with an SN74LVC595 shift register on `+3V3_IO`, its 100 nF drawn on `+3V3` from the copy source: the net `+3V3_IO` (fed by a 0 Ω from `+3V3`) has four power pins and no capacitor.

**How to check.** For each rail of the power structure (`NET-5`) with at least one power-input pin, look for a capacitor whose two pins sit on that rail and on a ground. Rails behind a 0 Ω or ferrite count separately (`DEC-8`).

**Fix.** At least one 100 nF ceramic per IC power pin close to the pin, plus bulk on the rail (`DEC-6`).

**References.** MT-101 "What is proper decoupling and why is it necessary?", "Localized high frequency decoupling recommendations"; AN4488 §8.3; Wikipedia, Decoupling capacitor.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-1` reports on it.

### `dec-1_no_decoupling`

<div class="berc-sheet" markdown>
![The test schematic dec-1_no_decoupling](../../assets/schematics/dec-1_no_decoupling.svg#only-light){ width="1605" }
![The test schematic dec-1_no_decoupling](../../assets/schematics/dec-1_no_decoupling-dark.svg#only-dark){ width="1605" }
</div>

```text
  warning    DEC-1 #8s5     +3V3_IO feeds 1 power pin of U1 and has no capacitor to a ground
                            net +3V3_IO
                            related: part U1
                            fix: a 100 nF ceramic from the rail to ground at each power pin, plus bulk on the rail
```

DEC-1 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-17_ratiometric_sensors`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-21_dc_return`, `ana-22_bias_divider_caps`, `ana-26_switch_supply`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `bom-4_placement`, `bom-4_resistor_arrays`, `bom-8_led_polarity`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `clk-10_crystal_frequency`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-18_clock_fan_out`, `clk-1_usb_can_without_crystal`, `clk-3_crystal_case_pads`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `conn-15_debug_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-2_gpio_protection`, `dbg-11_uart_spi_resistors`, `dbg-14_uart_console`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-2_swd_series_resistors`, `dbg-4_power_leds`, `dbg-7_enable_pulls`, `dbg-8_open_drain_pull_ups`, `dec-13_set_resistors`, `dec-3_stm32_vcap`, `dec-5_filter_capacitors`, `dec-8_source_side_caps`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-40_carried_cluster`, `draw-40_signal_branch`, `draw-56_whole_part`, `drv-10_gate_rating`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-14_inductive_loads`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `drv-1_gate_threshold`, `drv-20_on_resistance`, `drv-2_high_side_gates`, `drv-5_bleed_load`, `drv-6_back_to_back`, `drv-9_relay_flyback`, `eth-4_phy_address`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `gnd-1_split_grounds`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `hs-10_pair_polarity`, `hs-12_lane_directions`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `i2c-10_non_equal_pull_ups`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-1_no_pull_ups`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-10_connector_inputs`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-14_floating_straps`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_adc_alternate_unlabeled`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-17_pull_window`, `io-1_drive_sources`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-6_touch_inputs`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_series_pull`, `io-8_switched_pull`, `leak-1_rail_dividers`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-19_hidden_pins`, `lib-31_mount_attribute`, `lib-4_pin_types`, `lib-5_pin_counts`, `lib-7_hidden_reset_function`, `logic-3_fan_out`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `logic-8_polarity`, `lvl-10_high_output_levels`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-2_low_output_levels`, `lvl-4_translator_pull_ups`, `lvl-7_several_rails`, `lvl-9_gate_reference`, `mem-11_eeprom_write_protect`, `mem-4_flash_control_pins`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-6_analog_on_digital_pin`, `name-11_negative_rail_names`, `name-3_unnamed_voltage`, `pin-12_joined_sources`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_unfiltered_inputs`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-16_soft_start_and_timing`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-22_inductor_values`, `rail-24_open_enables`, `rail-25_low_input`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rate-10_led_current`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-13_diode_ratings`, `rate-22_zener_power`, `rate-24_led_reverse_voltage`, `seq-2_enable_loops`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `short-10_clamped_rails`, `short-11_output_conflict`, `short-12_pair_halves_tied`, `short-2_name_collision`, `short-5_fixture_short`, `short-5_supply_pins_swapped`, `short-6_io_tied_to_rail`, `short-6_sense_nets`, `short-7_shorted_ios`, `short-9_forward_diodes`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-13_vbus_sense`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-13_output_to_nowhere`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`, `wire-1_single_pin_nets`, `wire-5_signal_named_like_rail`, `wire-7_flag_on_wired_pin`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

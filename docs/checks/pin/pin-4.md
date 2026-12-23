# `PIN-4` No overcurrent protection on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Power inputs, the parts in series with them.

**What it catches.** A power input with no fuse, polyfuse, eFuse or current-limited switch between the connector and the board.

**Why it matters.** When a part on the board fails short (a ceramic capacitor cracked in assembly, a regulator whose switch fused), the source delivers whatever it can: a lab supply its limit, a battery or a 24 V industrial supply tens of amperes. Traces fuse, connectors melt, the battery heats. A fuse turns that into a dead board with a known cause.

**Example.** A board running from a 2S Li-ion pack through a buck regulator, no fuse: a cracked 1206 input capacitor shorts the pack through a 0.3 mm trace, which glows and lifts before anything else stops the current.

**How to check.** Walk from each input pin (`NET-5`) to the first load; a part of class fuse (`F` designator, library class) or an IC the library marks as eFuse or current-limited switch must be on the way. Inputs from a source that limits by itself (a USB host port, a project setting) may be exempted.

**Fix.** A fuse or polyfuse sized per `PIN-7`, `PIN-10`, `PIN-15`, or an eFuse that also covers inrush and overvoltage.

**References.** SLVA862A §1 (fuses, PTCs and active protection), §2 (discrete protection circuits); Fuseology "Selection Factors" 4 and 5 (overload current, maximum available fault current).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-4` reports on it.

### `pin-4_unfused_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-4_unfused_inputs](../../assets/schematics/pin-4_unfused_inputs.svg#only-light){ width="2544" }
![The test schematic pin-4_unfused_inputs](../../assets/schematics/pin-4_unfused_inputs-dark.svg#only-dark){ width="2544" }
</div>

```text
  warning    PIN-4 #h1d     power comes in on J1.1 (Pin_1) (+12V_IN) and reaches U1 with no fuse, polyfuse or eFuse on the way
                            net +12V_IN, pin J1.1
                            related: part U1
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
  warning    PIN-4 #2hw     power comes in on BT1.1 (+) (/VBAT) and reaches U2 with no fuse, polyfuse or eFuse on the way
                            net /VBAT, pin BT1.1
                            related: part U2
                            fix: a fuse or polyfuse sized per PIN-7, PIN-10, PIN-15 right after the connector, or an eFuse that also covers inrush and overvoltage
```

PIN-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-18_cable_filters`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-7_gauge_sense_leg`, `bkf-10_translator_pull_ups`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-16_precision_tolerance`, `bom-19_odd_one_out`, `bom-4_resistor_arrays`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-8_waiting_hubs`, `clk-14_push_pull_reset`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-17_watchdog_wired_hard`, `conn-11_contact_current`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-20_floating_frames`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-5_ground_per_pair`, `conn-6_spare_contacts`, `conn-9_two_way_on_logic`, `dbg-10_crowded_rail`, `dbg-11_uart_spi_resistors`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-23_spare_gpios`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-4_power_leds`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-8_open_drain_pull_ups`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-11_decade_apart`, `dec-1_no_decoupling`, `dec-2_too_little_on_a_rail`, `dec-4_ferrite_beads`, `dec-6_bulk_capacitance`, `dec-7_caps_per_pin`, `dec-7_caps_per_sheet`, `dec-8_source_side_caps`, `dec-9_bead_current`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-14_inductive_loads`, `drv-15_no_dead_time`, `drv-17_led_resistor`, `drv-20_on_resistance`, `drv-21_gate_near_threshold`, `drv-3_pwm_gate`, `drv-4_charge_pump_gates`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `drv-9_relay_flyback`, `eth-12_reset_before_clock`, `eth-2_rgmii_delay`, `eth-8_pair_order`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `gnd-6_barrier_ratings`, `hs-11_sideband`, `hs-13_source_side`, `hs-14_source_side`, `hs-1_coupling_capacitors`, `hs-3_buffered_clock`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-14_push_pull_translator`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-4_pull_up_to_signal`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-8_weak_pull_ups`, `io-17_pull_window`, `io-18_button_debounce`, `io-2_switch_selects`, `lay-14_barrier_distance`, `lay-16_narrow_supply_tracks`, `lay-25_hot_neighbours`, `leak-1_rail_dividers`, `leak-2_pins_into_other_domains`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-6_pulls_in_sleep`, `leak-7_battery_dividers`, `lib-10_exposed_pads`, `lib-2_standard_pinouts`, `lib-4_pin_types`, `lib-5_pin_counts`, `logic-4_total_current`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-1_foreign_pull_ups`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `lvl-9_gate_reference`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mux-5_debug_pins_reused`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-13_output_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-1_datasheet_kind`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-28_ntc_self_heating`, `pas-29_inrush_bypass`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-36_choke_for_a_slow_bus`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-4_backup_leakage`, `pas-5_megohm_dividers`, `pin-10_polyfuse_hold`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-3_series_parts`, `pin-5_unclamped_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-13_diode_ratings`, `rate-18_load_current`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-21_regulator_heat`, `rate-23_optocoupler_drive`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_shunt_power`, `rate-5_mosfet_heat`, `rate-6_regulator_current`, `rate-7_led_brightness`, `rate-8_temperature_ranges`, `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-7_module_antenna`, `rf-8_dc_feeds`, `rf-9_open_ports`, `seq-2_enable_loops`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-25_termination_without_power`, `short-10_clamped_rails`, `short-5_fixture_short`, `short-9_forward_diodes`, `test-1_unconnected_pins`, `test-3_harness_pins`, `test-4_forty_rails`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `usb-12_battery_devices`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

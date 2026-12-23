# `TEST-1` Unconnected pins without test points (optional report table)

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Unconnected pins (no net or a one-pin net), no-connect flags, test points.

**What it catches.** Pins that connect to nothing and have no test point: a report table of outputs and spare pins a reviewer may want to reach later.

**Why it matters.** An unconnected output is a signal nobody can observe once the board is built: the last stage of a chain, a clock output, a status pin. A pad costs nothing at layout; adding one later means a wire on a fine-pitch pin. The table is optional because most unconnected pins really are unused; the point is that someone decided.

**Example.** The serial output of the last 74HC595 in a 32-bit chain goes to no other part, so the MCU cannot read it. With a test point on it, a production test shifts a walking one through the chain and reads it back there after 32 clocks. Without the test point the chain can only be checked through its effects on the outputs.

**How to check.** Pins on a net of their own and no test point on that net; list them by part and pin type, outputs first. A pin with a no-connect flag is left out: the flag is the decision the check asks for. The pins `WIRE-8` reports make a finding of their own, which folds into that warning; the part's other unconnected pins (inputs `IO-1` reports, a pin alone on a named net) make a second one.

**Fix.** A test point on outputs and spare pins worth observing; an explicit no-connect flag on the rest (`WIRE-8`).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-1` reports on it.

### `test-1_unconnected_pins`

<div class="berc-sheet" markdown>
![The test schematic test-1_unconnected_pins](../../assets/schematics/test-1_unconnected_pins.svg#only-light){ width="1605" }
![The test schematic test-1_unconnected_pins](../../assets/schematics/test-1_unconnected_pins-dark.svg#only-dark){ width="1605" }
</div>

```text
  suggestion TEST-1 #cvv    U2: 1 pin unconnected, no test point can reach it: U2.6 IO (bidirectional)
                            part U2, pin U2.6
                            fix: a test point on outputs and spare pins worth observing; a no-connect flag on the rest
```

TEST-1 also fires on the test schematics of other checks: `ana-11_unused_channels`, `ana-14_common_mode`, `ana-23_kelvin_lines`, `ana-26_switch_supply`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-3_load_on_battery`, `bkf-11_vbus_on_rail`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-9_driven_while_off`, `bom-23_order_codes_differ`, `bom-4_placement`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `boot-5_no_bootloader_entry`, `boot-9_loaded_straps`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-5_internal_pull`, `conn-11_contact_current`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `conn-9_two_way_on_logic`, `dbg-15_builds`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-21_jtag_pulls`, `dbg-5_silent_flags`, `dbg-7_enable_pulls`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-13_set_resistors`, `dec-1_no_decoupling`, `dec-4_ferrite_beads`, `dec-7_regulator_caps`, `dec-8_source_side_caps`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-36_loop_and_stub_labels`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_power_text_clash`, `draw-40_signal_branch`, `draw-40_wire_through_label`, `drv-10_gate_rating`, `drv-13_switched_ground`, `drv-16_bootstrap`, `drv-17_led_resistor`, `drv-18_led_forward_voltage`, `drv-19_gate_resistor`, `drv-1_gate_threshold`, `drv-3_pwm_gate`, `drv-7_filter_inductors`, `drv-8_minimum_load`, `eth-10_powered_device`, `eth-13_magnetics_ratings`, `eth-14_strap_dividers`, `gnd-1_regulator_grounds`, `gnd-3_split_ground_joints`, `hs-11_sideband`, `hs-13_source_side`, `hs-4_pair_asymmetry`, `i2c-10_non_equal_pull_ups`, `i2c-17_address_straps`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-2_multiple_pull_ups`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-11_gate_pulls`, `io-12_output_enables`, `io-14_floating_straps`, `io-16_adc_alternate_unlabeled`, `io-16_pull_up_and_down`, `io-1_drive_sources`, `io-3_enable_pulls`, `io-6_touch_inputs`, `io-9_bootloader_outputs`, `leak-1_rail_dividers`, `leak-5_battery_leds`, `lib-10_exposed_pads`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-4_pin_types`, `lib-5_pin_counts`, `logic-3_fan_out`, `logic-7_mcu_open_drain_receiver`, `logic-7_open_drain`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-15_mosfet_on_fast_lines`, `lvl-8_shifted_ground`, `mem-10_ddr_reset_cke`, `mem-1_sd_pull_ups`, `mem-7_uhs_on_fixed_supply`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-6_analog_on_digital_pin`, `mux-7_signal_on_two_pins`, `name-11_negative_rail_names`, `name-3_unnamed_voltage`, `pas-12_snubbers`, `pas-17_stiff_capacitors`, `pas-32_stray_fields`, `pas-8_vibration`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-13_disabled_boost`, `rail-15_enable_levels`, `rail-16_soft_start_maximum`, `rail-17_open_mode_pins`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-5_diode_feed`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-14_signal_clamps`, `rate-17_tantalum_and_electrolytic`, `rate-19_pd_vbus_ratings`, `rate-20_termination_fault`, `rate-22_zener_power`, `rf-5_front_end_controls`, `seq-3_card_supply`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-1_uart_not_crossed`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-9_rs485_termination`, `test-4_forty_rails`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `usb-10_plug_rd`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-13_passive_loads`, `wire-1_single_pin_nets`, `wire-5_stacked_pin`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

# `WIRE-8` Unconnected pin without a no-connect flag

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3 |

**Data it needs:** graph, schematic drawing, drawing geometry. **Folds in:** [`TEST-1`](../test/test-1.md).

<!-- berc:facts-end -->

**Looks at.** The schematic drawing (no-connect flags, pin positions), pin types and nets.

**What it catches.** A pin of a fitted part that connects to nothing and carries no no-connect flag, also when a wire leaves it and ends nowhere. One finding per part lists its pins.

**Why it matters.** The flag is the designer's signature: "I read this pin and decided". An open pin without it is undecided, and a review cannot tell an intended spare from a forgotten input. Forgotten inputs float (`IO-1`), forgotten supply and ground pins leave a part half-powered.

**Example.** The second VDD pin of an MCU in LQFP48, placed at the far side of a large symbol and never wired: the pin is open, there is no flag, and the core runs from one supply pin until it browns out under load.

**How to check.** Pins on auto-named nets that reach no other pin, without a flag. Pins stacked at one point of the symbol count as one pin. Pins of type "unconnected" and "free" leave nothing to decide and are left out.

Neighbouring checks own the rest: an open input is `IO-1`, which reports it as floating; a pin alone on a named net is `WIRE-1`; the pins of a unit never placed are `LIB-14`. `TEST-1` lists the open pins of ICs as places no test point can reach; on the pins this check reports, its finding folds into this one. A flag settles all of them but `LIB-14`.

**Fix.** Connect the pin, or flag it after checking the datasheet for `WIRE-9`.

**References.** KiCad "Pin not connected" (`pin_not_connected`), section "No-connection flags"; catalogue `IO-1`, `WIRE-1`, `LIB-14`, `TEST-1`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-8` reports on it.

### `wire-8_open_pins`

<div class="berc-sheet" markdown>
![The test schematic wire-8_open_pins](../../assets/schematics/wire-8_open_pins.svg#only-light){ width="1119" }
![The test schematic wire-8_open_pins](../../assets/schematics/wire-8_open_pins-dark.svg#only-dark){ width="1119" }
</div>

```text
  warning    WIRE-8 #yrm    R1.2 has no connection and no no-connect flag: left open on purpose, or forgotten
                            part R1, pin R1.2
                            fix: connect the pin, or put a no-connect flag on it once the datasheet allows it to float
  warning    WIRE-8 #3f5    U1.1 (GND), U1.2 (GND) and U1.3 (OUT) have no connection and no no-connect flag: left open on purpose, or forgotten (also TEST-1)
                            part U1, pin U1.1, pin U1.2, pin U1.3
                            fix: connect the pin, or put a no-connect flag on it once the datasheet allows it to float
```

WIRE-8 also fires on the test schematics of other checks: `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-26_switch_supply`, `ana-4_shunt_kelvin`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-10_values`, `bom-11_packages`, `bom-13_variant_flags`, `bom-14_mpn`, `bom-15_lifecycle`, `bom-17_mpn_values`, `bom-1_different_parts`, `bom-1_values_a_step_apart`, `bom-20_parts_lock`, `bom-21_mpn_makers`, `bom-23_order_codes_differ`, `bom-3_assembly_mix`, `bom-4_placement`, `bom-9_graphic_symbols`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-7_flash_on_second_select`, `boot-9_loaded_straps`, `clk-3_crystal_case_pads`, `conn-10_few_grounds`, `conn-16_floating_shell`, `conn-2_gpio_protection`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-23_spare_gpios`, `dbg-5_silent_flags`, `dbg-7_enable_pulls`, `dbg-9_switch_bypass`, `dec-13_set_resistors`, `dec-3_stm32_vcap`, `dec-5_filter_capacitors`, `dec-7_caps_per_sheet`, `draw-29_pin_on_pin`, `draw-30_symbols_per_pin_group`, `draw-36_loop_and_stub_labels`, `draw-36_turned_parts`, `draw-39_bundle_as_labels`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_lined_up`, `draw-40_power_sideways`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-41_pin_lead`, `draw-41_test_points`, `draw-48_block_notes`, `draw-49_placeholders`, `draw-4_t_without_junction`, `draw-51_block_names`, `draw-56_whole_part`, `draw-58_labels_between_blocks`, `drv-13_switched_ground`, `drv-14_inductive_loads`, `drv-16_bootstrap`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `eth-14_strap_dividers`, `eth-5_bob_smith`, `hs-16_clock_outputs`, `hs-7_usb_dp_dm_swapped`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-12_smbus_devices`, `i2c-15_switch_channels`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-21_bus_capacitance`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_strap_gated_bus`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `io-11_pulled_off`, `io-16_adc_alternate_unlabeled`, `io-1_inputs`, `io-8_series_pull`, `io-9_bootloader_outputs`, `lay-10_large_pad_paste`, `lay-15_mounting_holes`, `lay-1_board_out_of_step`, `lay-20_connector_orientation`, `lay-21_no_revision`, `lay-21_revision_shown`, `lay-23_silk_print`, `lay-6_hidden_marks`, `lay-8_fiducials`, `lay-9_no_free_edges`, `leak-2_pins_into_other_domains`, `leak-3_spare_pins`, `lib-11_diode_polarity`, `lib-12_missing_courtyard`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-17_stale_links`, `lib-18_mirrored_footprint`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-20_board_footprint`, `lib-22_missing_model`, `lib-23_model_off_courtyard`, `lib-24_bare_pad`, `lib-25_scaled_model`, `lib-26_inch_model`, `lib-27_turned_model`, `lib-28_no_model_shown`, `lib-29_placed_ki_fields`, `lib-31_mount_attribute`, `lib-3_mosfet_pin_names`, `lib-7_hidden_reset_function`, `lib-8_chip_pads`, `lib-9_no_marks`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-15_mosfet_on_fast_lines`, `lvl-1_foreign_pull_ups`, `lvl-5_one_way_signals`, `lvl-9_gate_reference`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-8_ddr_zq`, `mux-4_reset_pin_as_gpio`, `pin-3_unprotected_outputs`, `rail-10_bootstrap_capacitors`, `rail-13_disabled_boost`, `rail-16_soft_start_and_timing`, `rail-18_bluepill_regulator`, `rail-18_module_schematic`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rate-19_pd_vbus_ratings`, `seq-7_supply_order`, `ser-11_rs485_enable_pulls`, `short-5_fixture_short`, `short-6_sense_nets`, `test-1_unconnected_pins`, `test-4_forty_rails`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-13_vbus_sense`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-13_passive_loads`, `wire-16_bus_members`, `wire-1_single_pin_nets`, `wire-3_dangling_labels`.

<!-- berc:generated-end -->

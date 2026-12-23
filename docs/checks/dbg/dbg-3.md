# `DBG-3` No LEDs on the board at all: suggest at least one for debug

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Part classes (LED).

**What it catches.** A board with an MCU and not a single LED.

**Why it matters.** An LED is the cheapest output a board has: it shows "alive" before any UART, probe or software on the PC works, it tells a technician on the line whether the firmware booted, and it is the last way to signal a fault when everything else is down. Leaving it out saves a few cents and costs hours at bring-up.

**Example.** A sensor node whose only interface is a radio: when the radio does not join, there is nothing to say whether the MCU runs at all, so every field return goes to the bench.

**How to check.** Count parts of the LED class (designator `D`/`LED` with an LED symbol or footprint); none on a board with a programmable part is a finding.

**Fix.** One LED on a free GPIO (`DBG-16`), 1-2 mA is enough with a modern high-efficiency LED.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-3` reports on it.

### `dbg-3_no_leds`

<div class="berc-sheet" markdown>
![The test schematic dbg-3_no_leds](../../assets/schematics/dbg-3_no_leds.svg#only-light){ width="1217" }
![The test schematic dbg-3_no_leds](../../assets/schematics/dbg-3_no_leds-dark.svg#only-dark){ width="1217" }
</div>

```text
  suggestion DBG-3 #6gr     no LED on the board of U1: nothing shows that the firmware runs
                            part U1
                            fix: one LED on a free GPIO (DBG-16); 1-2 mA is enough
```

DBG-3 also fires on the test schematics of other checks: `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-15_shunt_range`, `ana-17_ratiometric_sensors`, `ana-19_dac_load`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-2_clock_beside_analog`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `bat-3_load_on_battery`, `bat-6_low_lockout`, `bkf-10_translator_pull_ups`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-16_precision_tolerance`, `bom-19_odd_one_out`, `bom-4_placement`, `bom-4_resistor_arrays`, `boot-10_fpga_configuration_pins`, `boot-11_late_straps`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `clk-10_crystal_frequency`, `clk-11_low_speed_crystal`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `clk-17_watchdog_wired_hard`, `clk-18_clock_fan_out`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-2_load_capacitors`, `clk-3_crystal_case_pads`, `clk-5_internal_pull`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `clk-9_heavy_crystal`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-2_gpio_protection`, `conn-3_one_way_on_bus`, `conn-5_ground_per_pair`, `conn-9_two_way_on_logic`, `dbg-11_uart_spi_resistors`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-17_swd_without_reset`, `dbg-18_bus_access`, `dbg-19_target_voltage`, `dbg-20_stuck_bus`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-2_swd_series_resistors`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-9_switch_bypass`, `dec-11_decade_apart`, `dec-2_too_little_on_a_rail`, `dec-3_stm32_vcap`, `dec-7_caps_per_pin`, `dec-7_regulator_caps`, `drv-10_gate_rating`, `drv-11_body_diodes`, `drv-12_base_resistor`, `drv-13_switched_ground`, `drv-14_inductive_loads`, `drv-1_gate_threshold`, `drv-20_on_resistance`, `drv-21_gate_near_threshold`, `drv-2_high_side_gates`, `drv-3_pwm_gate`, `drv-5_bleed_load`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `drv-9_relay_flyback`, `err-1_errata_in_the_circuit`, `eth-11_series_resistors`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-6_ref_clk_direction`, `gnd-1_split_grounds`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `hs-10_pair_polarity`, `hs-12_lane_directions`, `hs-13_source_side`, `hs-15_mipi_lane_parts`, `hs-1_coupling_capacitors`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-13_pulled_into_reset`, `io-14_floating_straps`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_adc_alternate_unlabeled`, `io-16_pull_up_and_down`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-17_pull_window`, `io-1_drive_sources`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_series_pull`, `io-8_switched_pull`, `leak-2_pins_into_other_domains`, `leak-3_spare_pins`, `leak-4_closed_contacts`, `leak-7_battery_dividers`, `lib-1_pin_names`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-8_polarity`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `lvl-9_gate_reference`, `mem-10_ddr_reset_cke`, `mem-11_eeprom_write_protect`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-4_flash_control_pins`, `mem-5_card_detect_switch`, `mem-6_emmc_supply_and_reset`, `mem-7_uhs_on_fixed_supply`, `mem-8_ddr_zq`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-6_analog_on_digital_pin`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-10_active_low_unmarked`, `name-3_unnamed_voltage`, `name-4_uart_names`, `name-9_io_order`, `pas-15_capacitors_that_reverse`, `pas-22_resistor_drift`, `pas-23_high_voltage_divider`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-28_ntc_self_heating`, `pas-40_mixed_grades`, `pas-4_backup_leakage`, `pin-16_sagging_inputs`, `pin-3_unprotected_outputs`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-18_module_schematic`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-24_open_enables`, `rate-13_diode_ratings`, `rate-18_load_current`, `rate-19_pd_vbus_ratings`, `rate-22_zener_power`, `rate-23_optocoupler_drive`, `rf-5_front_end_controls`, `rf-6_radio_crystal_tolerance`, `rf-9_open_ports`, `seq-3_card_supply`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `ser-11_rs485_enable_pulls`, `ser-15_can_mode_pins`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-22_parasitic_power`, `ser-2_chip_select_grounded`, `ser-3_can_termination_switch`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `short-11_output_conflict`, `short-12_pair_halves_tied`, `short-5_fixture_short`, `short-6_io_tied_to_rail`, `short-6_logic_driven_names`, `short-6_sense_nets`, `short-7_shorted_ios`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-4_shield`, `usb-7_two_terminations`, `usb-9_cc_tied`, `wire-13_output_to_nowhere`, `wire-1_single_pin_nets`, `wire-5_signal_named_like_rail`.

<!-- berc:generated-end -->

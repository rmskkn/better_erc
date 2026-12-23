# `RAIL-5` Power net with loads but no source

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, values, rails. **Folds in:** [`RAIL-1`](rail-1.md).

<!-- berc:facts-end -->

**Looks at.** Power structure with sources (regulators, connectors, switches, ties).

**What it catches.** A rail with power-input pins and capacitors on it but no source: no regulator output, no connector power pin, no switch, ferrite or 0 Ω from a sourced net.

**Why it matters.** KiCad's ERC only knows pin types: one PWR_FLAG on the net, or a symbol pin typed power output, silences it. A ferrite or 0 Ω deleted while tidying the sheet leaves a named rail that looks fine and powers nothing; the parts on it then back-power through their IO pins.

**Example.** The positive supply net of two quad op-amps has no source in the schematic and none on the PCB: its tracks join the supply pins and the decoupling capacitors to each other only. All the analog channels read garbage, and the op-amp inputs are back-powered from the IO pins. The missing link is a ferrite from the 5 V input.

**How to check.** Walk each rail back through two-pin series parts (ferrites, 0 Ω, fuses, switches) until a source is found (`NET-5` needs sources and ties for this); a rail with loads and no source is the finding. A resistor above `max_feed` stops the walk, except into a rail a zener holds to ground: a series resistor with a zener shunt (a supply through 330 Ω, a 5.1 V zener on the rail) is a shunt regulator, and the rail is sourced. A zener alone, with no resistor from a sourced rail, sources nothing. A diode whose anode sits on a rail with a voltage sources its cathode's net: a reverse-protection or diode-OR feed (a 1N4148 from `+12V` into an LDO's input) is a source even when nothing on the sheet reaches `+12V`, which is that rail's own finding. The diode passes power only from anode to cathode, and the cathode's net gets no voltage of its own (it sits a diode drop below the rail). `RAIL-1` reads sources the same way.

**Fix.** Add the missing link; put a test point on every rail so bring-up measures it first.

**References.** KiCad ERC "Power pins and power flags".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-5"]`, or for one run with `--set RAIL-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-5.max_feed` | 100 Ω | the largest series resistor that still feeds a rail (an RC filter, a shunt) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-5` reports on it.

### `rail-5_diode_feed`

<div class="berc-sheet" markdown>
![The test schematic rail-5_diode_feed](../../assets/schematics/rail-5_diode_feed.svg#only-light){ width="576" }
![The test schematic rail-5_diode_feed](../../assets/schematics/rail-5_diode_feed-dark.svg#only-dark){ width="576" }
</div>

```text
  error      RAIL-5 #mag    /VIN_REV has loads (U2 and C2) but no source: no regulator, connector, switch or series part brings power to it (also RAIL-1)
                            net /VIN_REV
                            related: part C2, part U2
                            fix: add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail
```

### `rail-5_unsourced_rail`

<div class="berc-sheet" markdown>
![The test schematic rail-5_unsourced_rail](../../assets/schematics/rail-5_unsourced_rail.svg#only-light){ width="2493" }
![The test schematic rail-5_unsourced_rail](../../assets/schematics/rail-5_unsourced_rail-dark.svg#only-dark){ width="2493" }
</div>

```text
  error      RAIL-5 #tz6    +3V3_WEAK has loads (U8 and U9) but no source: no regulator, connector, switch or series part brings power to it (also RAIL-1)
                            net +3V3_WEAK
                            related: part U8, part U9
                            fix: add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail
  error      RAIL-5 #mr2    +5V0_FLT has loads (U1 and U2 and C1 and C2) but no source: no regulator, connector, switch or series part brings power to it (also RAIL-1)
                            net +5V0_FLT
                            related: part C1, part C2, part U1, part U2
                            fix: add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail
```

### `rail-5_zener_shunt`

<div class="berc-sheet" markdown>
![The test schematic rail-5_zener_shunt](../../assets/schematics/rail-5_zener_shunt.svg#only-light){ width="683" }
![The test schematic rail-5_zener_shunt](../../assets/schematics/rail-5_zener_shunt-dark.svg#only-dark){ width="683" }
</div>

```text
  error      RAIL-5 #91r    /+V_ISO has loads (U3 and C3) but no source: no regulator, connector, switch or series part brings power to it (also RAIL-1)
                            net /+V_ISO
                            related: part C3, part U3
                            fix: add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail
  error      RAIL-5 #gn5    /+V_NOZ has loads (U2 and C2) but no source: no regulator, connector, switch or series part brings power to it (also RAIL-1)
                            net /+V_NOZ
                            related: part C2, part U2
                            fix: add the missing link (a ferrite or 0 Ω from the rail meant to feed it); put a test point on every rail
```

RAIL-5 also fires on the test schematics of other checks: `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-13_adc_full_scale`, `ana-14_common_mode`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-17_ratiometric_sensors`, `ana-19_dac_load`, `ana-1_adc_source_resistance`, `ana-20_analog_input_rating`, `ana-21_dc_return`, `ana-22_bias_divider_caps`, `ana-23_kelvin_lines`, `ana-26_switch_supply`, `ana-2_clock_beside_analog`, `ana-3_shunt_filters`, `ana-4_shunt_kelvin`, `ana-5_reference_divider`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bat-6_low_lockout`, `bom-4_placement`, `bom-8_led_polarity`, `boot-10_fpga_configuration_pins`, `boot-11_late_straps`, `boot-2_shared_straps`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-7_flash_on_second_select`, `boot-9_loaded_straps`, `clk-10_crystal_frequency`, `clk-11_low_speed_crystal`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-15_shared_reset`, `clk-16_rtc_without_crystal`, `clk-18_clock_fan_out`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-2_load_capacitors`, `clk-3_crystal_case_pads`, `clk-4_crystal_pin_loads`, `clk-5_reset_pull_ups`, `clk-6_reset_buttons`, `clk-7_reset_capacitors`, `clk-8_crystal_load`, `clk-9_heavy_crystal`, `conn-10_few_grounds`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dbg-15_builds`, `dec-10_unsourced_bypass`, `dec-13_set_resistors`, `dec-5_filter_capacitors`, `dec-7_regulator_caps`, `draw-12_right_to_left`, `draw-15_distant_decoupling`, `draw-40_carried_cluster`, `draw-56_whole_part`, `draw-56_wire_would_do`, `drv-16_bootstrap`, `drv-18_led_forward_voltage`, `drv-19_gate_resistor`, `drv-5_bleed_load`, `err-1_errata_in_the_circuit`, `eth-10_powered_device`, `eth-11_series_resistors`, `eth-14_strap_dividers`, `eth-1_centre_taps`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `eth-9_phy_crystal_tolerance`, `hs-10_pair_polarity`, `hs-12_lane_directions`, `hs-15_mipi_lane_parts`, `hs-16_clock_outputs`, `hs-2_exchanged_lanes`, `hs-3_buffered_clock`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `hs-9_choke_on_lanes`, `i2c-10_non_equal_pull_ups`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-1_no_pull_ups`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-10_connector_inputs`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-13_pulled_into_reset`, `io-14_floating_straps`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-16_adc_alternate`, `io-16_sense_divider`, `io-16_thermistor_divider`, `io-1_drive_sources`, `io-3_enable_pulls`, `io-7_button_pulls`, `io-8_fet_switched_pull`, `io-8_internal_pulls`, `io-8_series_pull`, `io-8_switched_pull`, `io-9_bootloader_outputs`, `lay-17_far_capacitor`, `leak-3_spare_pins`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `logic-8_polarity`, `lvl-10_high_output_levels`, `lvl-12_direction_pins`, `lvl-2_low_output_levels`, `lvl-3_dead_weight_translators`, `mem-10_ddr_reset_cke`, `mem-11_eeprom_write_protect`, `mem-1_sd_pull_ups`, `mem-2_byte_lanes`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-6_analog_on_digital_pin`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-11_negative_rail_names`, `pas-10_hold_capacitors`, `pas-11_class_3_capacitors`, `pas-12_snubbers`, `pas-19_resistor_ahead_of_clamp`, `pas-6_timing_capacitors`, `pas-7_signal_capacitors`, `pas-8_vibration`, `pas-9_singing_capacitors`, `rail-10_bootstrap_capacitors`, `rail-16_soft_start_and_timing`, `rail-16_soft_start_maximum`, `rail-18_module_schematic`, `rail-1_unpowered_pins`, `rate-10_led_current`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-14_signal_clamps`, `rate-16_dc_bias`, `rate-19_pd_vbus_ratings`, `rate-24_led_reverse_voltage`, `rate-31_series_capacitors`, `rf-6_radio_crystal_tolerance`, `seq-3_card_supply`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-21_modem_lines`, `ser-22_parasitic_power`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-2_chip_select_grounded`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-11_output_conflict`, `short-12_pair_halves_tied`, `short-2_name_collision`, `short-5_supply_pins_swapped`, `short-6_io_tied_to_rail`, `short-6_logic_driven_names`, `short-6_sense_nets`, `short-7_shorted_ios`, `test-4_bootstrap_nodes`, `test-6_bring_up_nets`, `usb-11_one_orientation`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `wire-10_hidden_power_pins`, `wire-13_output_to_nowhere`, `wire-2_similar_names`, `wire-5_signal_named_like_rail`, `wire-7_flag_on_wired_pin`, `wire-8_open_pins`.

<!-- berc:generated-end -->

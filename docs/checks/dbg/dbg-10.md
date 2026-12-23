# `DBG-10` Many things on one power net: suggest splitting with a 0R before each power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-5` |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Rails (`NET-5`), power input pins per part.

**What it catches.** A rail that feeds many parts' supply pins with no 0 Ω, ferrite or jumper between the rail and any of them.

**Why it matters.** When the rail is shorted or draws too much, there is no way to find the culprit short of lifting parts; with a 0 Ω per branch each load can be isolated and its current measured. The same footprint also becomes the place for a ferrite if one branch turns out noisy, and lets one block be left unpowered in a variant.

**Example.** The supply rail of a board's analog buffers has no source: the ferrite or 0 Ω that should feed it from the 5 V input is missing, and the rework has to add one between two pads that were never there (`RAIL-5`). A design with a branch footprint per block makes that both visible in the schematic and trivial to bodge.

**How to check.** Count supply pins of distinct parts on each rail; above a threshold (say five parts, or several functional blocks) with no series part per branch is a finding.

**Fix.** A 0 Ω (or ferrite, or solder jumper) at the start of each block's branch.

**References.** Ott, *Electromagnetic Compatibility Engineering*, chapter 11 (decoupling and power distribution).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DBG-10"]`, or for one run with `--set DBG-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DBG-10.max_parts` | 5 | the most parts a rail feeds directly before a branch footprint is suggested |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-10` reports on it.

### `dbg-10_crowded_rail`

<div class="berc-sheet" markdown>
![The test schematic dbg-10_crowded_rail](../../assets/schematics/dbg-10_crowded_rail.svg#only-light){ width="2696" }
![The test schematic dbg-10_crowded_rail](../../assets/schematics/dbg-10_crowded_rail-dark.svg#only-dark){ width="2696" }
</div>

```text
  suggestion DBG-10 #qmq    +3V3 feeds 6 parts directly (U1, U2, U3, U4, U5 and U6): no branch can be isolated or measured
                            net +3V3
                            related: part U1, part U2, part U3, part U4, part U5, part U6
                            max_parts = 5 (derived DBG-10 default)
                            fix: a 0 Ω (or ferrite, or solder jumper) at the start of each block's branch
```

DBG-10 also fires on the test schematics of other checks: `ana-14_common_mode`, `ana-15_shunt_range`, `ana-19_dac_load`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-9_capacitive_loads`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-6_low_lockout`, `bkf-10_translator_pull_ups`, `bkf-12_pull_ups_to_switched_rail`, `bkf-9_driven_while_off`, `boot-10_fpga_configuration_pins`, `boot-11_late_straps`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-17_watchdog_wired_hard`, `clk-18_clock_fan_out`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-9_heavy_crystal`, `conn-1_bare_lines`, `dbg-15_builds`, `dbg-19_target_voltage`, `dbg-20_stuck_bus`, `dbg-23_spare_gpios`, `dbg-5_silent_flags`, `dbg-9_switch_bypass`, `dec-13_set_resistors`, `dec-3_stm32_vcap`, `drv-13_switched_ground`, `drv-16_bootstrap`, `err-1_errata_in_the_circuit`, `eth-11_series_resistors`, `eth-12_reset_before_clock`, `eth-2_rgmii_delay`, `eth-3_mdio_pull_up`, `eth-4_phy_address`, `eth-6_ref_clk_direction`, `eth-8_pair_order`, `eth-9_phy_crystal_tolerance`, `gnd-2_isolated_converters`, `hs-10_pair_polarity`, `hs-11_sideband`, `hs-12_lane_directions`, `hs-13_source_side`, `hs-14_source_side`, `hs-16_clock_outputs`, `hs-1_coupling_capacitors`, `hs-2_exchanged_lanes`, `hs-3_buffered_clock`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-8_line_capacitance`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-15_switch_channels`, `i2c-17_address_straps`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-5_address_collision`, `i2c-6_coarse_connectors`, `i2c-8_weak_pull_ups`, `io-12_output_enables`, `io-13_pulled_into_reset`, `io-14_floating_straps`, `io-17_pull_window`, `io-2_switch_selects`, `io-3_enable_pulls`, `io-9_bootloader_outputs`, `lib-10_exposed_pads`, `lib-5_pin_counts`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-3_fan_out`, `logic-5_waiting_controllers`, `logic-8_polarity`, `lvl-10_high_output_levels`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-15_mosfet_on_fast_lines`, `lvl-1_foreign_pull_ups`, `lvl-2_low_output_levels`, `lvl-5_one_way_signals`, `lvl-8_shifted_ground`, `mem-11_eeprom_write_protect`, `mem-12_card_power`, `mem-2_byte_lanes`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-7_signal_on_two_pins`, `pas-13_output_capacitors`, `pas-1_datasheet_kind`, `pas-25_shunt_technology`, `pas-30_ferrite_saturation`, `pas-36_choke_for_a_slow_bus`, `pas-6_timing_capacitors`, `rail-10_bootstrap_capacitors`, `rail-11_feedback_sense_point`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-17_open_mode_pins`, `rail-18_parallel_regulators`, `rail-22_inductor_values`, `rail-24_open_enables`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rate-14_signal_clamps`, `rate-21_regulator_heat`, `rf-1_tuning_network`, `rf-2_pi_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-8_dc_feeds`, `rf-9_open_ports`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-15_can_mode_pins`, `ser-17_logic_supply`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-1_uart_not_crossed`, `ser-21_modem_lines`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-2_chip_select_grounded`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `test-4_forty_rails`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-2_side_contacts`.

<!-- berc:generated-end -->

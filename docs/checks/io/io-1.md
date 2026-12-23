# `IO-1` Input pin without a drive source

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1, NET-10 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Pin types, smart about resistors and FETs.

**What it catches.** A net with one or more input pins and nothing that can set its level: no output, no bidirectional pin, no resistor to a rail, no FET or switch that connects it to one.

**Why it matters.** A CMOS input left open floats somewhere between the rails, picks up whatever couples into it and can sit in the threshold region, where both input transistors conduct: random readings, oscillation, and several milliamperes of shoot-through per input (SCBA004E §1). On an enable or a mode pin the part does something different from board to board.

**Example.** A comparator's output stage removed in a revision while the MCU's `~ALERT` input stays on the net with nothing else: the IRQ fires at random and the low-power mode never holds.

**How to check.** From KiCad pin types (`IMP-1`), list nets whose pins are all inputs (and passives). A resistor counts as a source when its far end is a rail or a driven net; a FET or switch counts when its other side is (`NET-10`); a connector alone does not (`IO-10`). A regulator's bootstrap pin (`CB`, `BST`, `BOOT`) with a capacitor on its net is left out: the regulator drives that node from its switching node through the capacitor.

**Fix.** A driver or a pull to the safe level.

**References.** SCBA004E §1, §5; AN4899 §6.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-1` reports on it.

### `io-1_drive_sources`

<div class="berc-sheet" markdown>
![The test schematic io-1_drive_sources](../../assets/schematics/io-1_drive_sources.svg#only-light){ width="2881" }
![The test schematic io-1_drive_sources](../../assets/schematics/io-1_drive_sources-dark.svg#only-dark){ width="2881" }
</div>

```text
  warning    IO-1 #hq4      U4.5 (CB2) on /BST2_OPEN: nothing drives the net, the input floats
                            net /BST2_OPEN, pin U4.5
                            fix: a driver, or a pull to the safe level
  warning    IO-1 #kdm      U2.3 (A1) on /IN_CAP_ONLY: nothing drives the net, the input floats
                            net /IN_CAP_ONLY, pin U2.3
                            fix: a driver, or a pull to the safe level
  warning    IO-1 #4b9      U3.3 (A1) on /IN_DEAD: nothing drives the net, the input floats
                            net /IN_DEAD, pin U3.3
                            fix: a driver, or a pull to the safe level
```

IO-1 also fires on the test schematics of other checks: `ana-11_unused_channels`, `ana-21_dc_return`, `ana-3_shunt_filters`, `ana-9_capacitive_loads`, `bat-2_thermistor_pins`, `bkf-4_live_output`, `bom-23_order_codes_differ`, `bom-4_placement`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `boot-5_no_bootloader_entry`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-5_internal_pull`, `clk-5_reset_pull_ups`, `conn-19_high_voltage_next_to_logic`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `dbg-21_jtag_pulls`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-1_no_decoupling`, `dec-4_ferrite_beads`, `dec-8_source_side_caps`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-36_loop_and_stub_labels`, `draw-40_carried_cluster`, `drv-13_switched_ground`, `drv-14_fan_connector`, `drv-14_fan_header`, `drv-16_bootstrap`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `eth-14_strap_dividers`, `gnd-1_regulator_grounds`, `gnd-3_split_ground_joints`, `hs-11_sideband`, `hs-12_lane_directions`, `hs-14_source_side`, `hs-16_clock_outputs`, `hs-1_coupling_capacitors`, `hs-2_exchanged_lanes`, `hs-4_pair_asymmetry`, `i2c-10_non_equal_pull_ups`, `i2c-17_address_straps`, `i2c-1_no_pull_ups`, `i2c-2_multiple_pull_ups`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-12_output_enables`, `io-14_floating_straps`, `lay-25_hot_neighbours`, `leak-1_rail_dividers`, `lib-10_exposed_pads`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-4_pin_types`, `logic-3_fan_out`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-15_mosfet_on_fast_lines`, `lvl-8_shifted_ground`, `mem-10_ddr_reset_cke`, `mem-6_emmc_supply_and_reset`, `mux-4_reset_pin_as_gpio`, `mux-6_analog_on_digital_pin`, `pas-10_hold_capacitors`, `pas-25_shunt_technology`, `pas-27_array_neighbours`, `pas-6_timing_capacitors`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `rail-13_disabled_boost`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-19_unfiltered_analog_supply`, `rail-24_open_enables`, `rail-5_unsourced_rail`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-14_signal_clamps`, `rate-20_termination_fault`, `rate-4_mosfet_vds`, `rf-1_tuning_network`, `rf-3_dc_blocks`, `rf-4_test_access`, `rf-5_front_end_controls`, `rf-8_dc_feeds`, `seq-8_reset_by_rc`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-9_rs485_termination`, `test-4_forty_rails`, `test-4_rail_test_points`, `usb-1_no_rd`, `usb-2_side_contacts`, `wire-2_similar_names`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

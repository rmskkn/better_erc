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

**Example.** On B200A the serial output of the last 74HC595 in the 32-bit chain (`EX4_QH_CHK`) goes to TP1401 only: the MCU cannot read it, but the test plan shifts a walking one through the chain and reads it back on TP1401 after 32 clocks. Without the test point the chain could only be checked through its effects on the outputs.

**How to check.** Pins on a net of their own and no test point on that net; list them by part and pin type, outputs first. A pin with a no-connect flag is left out: the flag is the decision the check asks for.

**Fix.** A test point on outputs and spare pins worth observing; an explicit no-connect flag on the rest (`WIRE-8`).

**References.** B200A test plan P3 (chain readback on TP1401); B200A schematic review §4 (shift-register chain).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-1` reports on it.

### `test-1_unconnected_pins`

<div class="berc-sheet" markdown>
![The test schematic test-1_unconnected_pins](../../assets/schematics/test-1_unconnected_pins.svg#only-light){ width="1605" }
![The test schematic test-1_unconnected_pins](../../assets/schematics/test-1_unconnected_pins-dark.svg#only-dark){ width="1605" }
</div>

```text
  suggestion TEST-1 #7hs    U2: 2 pins unconnected, no test point can reach them: U2.4 QH (output), U2.6 IO (bidirectional)
                            part U2, pin U2.4, pin U2.6
                            fix: a test point on outputs and spare pins worth observing; a no-connect flag on the rest
```

TEST-1 also fires on the test schematics of other checks: `ana-11_unused_channels`, `ana-12_comparator_hysteresis`, `ana-26_switch_supply`, `ana-4_shunt_kelvin`, `bom-4_placement`, `clk-5_internal_pull`, `conn-10_few_grounds`, `conn-16_floating_shell`, `conn-2_gpio_protection`, `conn-4_no_ground`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-7_enable_pulls`, `dec-10_unsourced_bypass`, `dec-1_no_decoupling`, `dec-4_ferrite_beads`, `dec-7_regulator_caps`, `dec-8_source_side_caps`, `draw-12_right_to_left`, `draw-30_symbols_per_pin_group`, `draw-36_loop_and_stub_labels`, `draw-39_bundle_as_labels`, `draw-40_bend_before_symbol`, `draw-40_carried_cluster`, `draw-40_lined_up`, `draw-40_power_sideways`, `draw-40_power_text_clash`, `draw-40_sideways_symbol`, `draw-40_signal_branch`, `draw-40_stub_column`, `draw-40_tie_detour`, `draw-40_wire_through_label`, `draw-51_block_names`, `draw-56_whole_part`, `draw-58_labels_between_blocks`, `drv-14_inductive_loads`, `drv-17_led_resistor`, `drv-5_inverter_gate_resistor`, `drv-6_back_to_back`, `gnd-3_split_ground_joints`, `hs-4_pair_asymmetry`, `i2c-10_non_equal_pull_ups`, `i2c-18_isolated_segment`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_strap_gated_bus`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-16_adc_alternate_unlabeled`, `io-16_pull_up_and_down`, `io-1_drive_sources`, `io-6_touch_inputs`, `io-8_series_pull`, `leak-1_rail_dividers`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-19_hidden_pins`, `lib-29_placed_ki_fields`, `lib-31_mount_attribute`, `logic-3_fan_out`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_mcu_switched_resistor`, `logic-7_open_drain`, `lvl-9_gate_reference`, `mem-10_ddr_reset_cke`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-8_ddr_zq`, `name-11_negative_rail_names`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `rail-18_module_schematic`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-5_diode_feed`, `ser-14_can_split_termination`, `short-5_fixture_short`, `short-6_sense_nets`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `usb-10_plug_rd`, `usb-16_vbus_gnd_pins`, `usb-20_dead_battery`, `usb-4_shield`, `usb-9_cc_tied`, `wire-11_unnamed_nets`, `wire-13_passive_loads`, `wire-1_single_pin_nets`.

<!-- berc:generated-end -->

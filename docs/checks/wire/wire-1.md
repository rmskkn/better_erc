# `WIRE-1` Net with a single pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** The netlist.

**What it catches.** A named net that reaches exactly one pin: a label with no partner, or two labels meant to be one net but spelled differently, so each half is a net of its own.

**Why it matters.** A label is a promise that the signal goes somewhere else. When the other end is missing or misspelled, the schematic still looks connected on both sheets, and nothing on the PCB joins the two pins. The ratsnest shows no airwire, so the layout is "complete" with the net open.

**Example.** `UART2_TX` on the MCU sheet and `UART_2_TX` on the connector sheet: two one-pin nets, and a debug UART that never prints. Auto-named nets of unconnected pins (`unconnected-(U1-PA3)`) are one-pin nets on purpose and are not reported.

**How to check.** Count the pins per net; report named nets with one pin, and point at `WIRE-2` when another net with a near-identical name exists.

**Fix.** Rename one label to match, or delete it and mark the pin no-connect (`WIRE-8`).

**References.** KiCad "Label connected to only one pin" (`isolated_pin_label`, 10.0); Altium ERC "Nets with Only One Pin".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only WIRE-1` reports on it.

### `wire-1_bus_member_named_deeper`

<div class="berc-sheet" markdown>
![The test schematic wire-1_bus_member_named_deeper](../../assets/schematics/wire-1_bus_member_named_deeper.svg#only-light){ width="2933" }
![The test schematic wire-1_bus_member_named_deeper](../../assets/schematics/wire-1_bus_member_named_deeper-dark.svg#only-dark){ width="2933" }
</div>

```text
  warning    WIRE-1 #0z5    /Connector/SIG_B reaches one pin only (R2.1): a label without a partner, or a misspelled one
                            net /Connector/SIG_B, pin R2.1
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
```

### `wire-1_bus_member_named_on_root`

<div class="berc-sheet" markdown>
![The test schematic wire-1_bus_member_named_on_root](../../assets/schematics/wire-1_bus_member_named_on_root.svg#only-light){ width="2912" }
![The test schematic wire-1_bus_member_named_on_root](../../assets/schematics/wire-1_bus_member_named_on_root-dark.svg#only-dark){ width="2912" }
</div>

```text
  warning    WIRE-1 #csh    /Matrix/SIG_B reaches one pin only (R4.1): a label without a partner, or a misspelled one
                            net /Matrix/SIG_B, pin R4.1
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
  warning    WIRE-1 #m1e    /SIG_C reaches one pin only (R2.1): a label without a partner, or a misspelled one
                            net /SIG_C, pin R2.1
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
```

### `wire-1_single_pin_nets`

<div class="berc-sheet" markdown>
![The test schematic wire-1_single_pin_nets](../../assets/schematics/wire-1_single_pin_nets.svg#only-light){ width="548" }
![The test schematic wire-1_single_pin_nets](../../assets/schematics/wire-1_single_pin_nets-dark.svg#only-dark){ width="548" }
</div>

```text
  warning    WIRE-1 #99f    /UART2_TX reaches one pin only (U1.1): a label without a partner, or a misspelled one
                            net /UART2_TX, pin U1.1
                            similar net (WIRE-2) = /UART_2_TX (derived the names equal once case, separators and markers are normalised)
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
  warning    WIRE-1 #mfn    /UART_2_TX reaches one pin only (J1.1): a label without a partner, or a misspelled one
                            net /UART_2_TX, pin J1.1
                            similar net (WIRE-2) = /UART2_TX (derived the names equal once case, separators and markers are normalised)
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
```

### `wire-1_unlabelled_bus_apart`

<div class="berc-sheet" markdown>
![The test schematic wire-1_unlabelled_bus_apart](../../assets/schematics/wire-1_unlabelled_bus_apart.svg#only-light){ width="1089" }
![The test schematic wire-1_unlabelled_bus_apart](../../assets/schematics/wire-1_unlabelled_bus_apart-dark.svg#only-dark){ width="1089" }
</div>

```text
  warning    WIRE-1 #ssb    /Controller/SIG_CS reaches one pin only (R2.1): a label without a partner, or a misspelled one
                            net /Controller/SIG_CS, pin R2.1
                            similar net (WIRE-2) = /SIG_CS (derived the names equal once case, separators and markers are normalised)
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
  warning    WIRE-1 #6q8    /SIG_CS reaches one pin only (R5.1): a label without a partner, or a misspelled one
                            net /SIG_CS, pin R5.1
                            similar net (WIRE-2) = /Controller/SIG_CS (derived the names equal once case, separators and markers are normalised)
                            fix: rename the label to match its partner, or delete it and mark the pin no-connect (WIRE-8)
```

WIRE-1 also fires on the test schematics of other checks: `ana-14_common_mode`, `ana-23_kelvin_lines`, `ana-26_switch_supply`, `ana-9_capacitive_loads`, `bat-1_bare_cells`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-4_live_output`, `bom-12_mpn_vs_fields`, `bom-8_led_polarity`, `boot-1_floating_boot_pin`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `clk-5_internal_pull`, `conn-11_contact_current`, `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `conn-14_ffc_same_side`, `conn-16_floating_shell`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-3_one_way_on_bus`, `conn-4_no_ground`, `dbg-15_builds`, `dbg-16_heartbeat_led`, `dbg-17_swd_without_reset`, `dbg-21_jtag_pulls`, `dbg-5_silent_flags`, `dbg-9_switch_bypass`, `dec-10_unsourced_bypass`, `dec-1_no_decoupling`, `dec-4_ferrite_beads`, `dec-7_regulator_caps`, `dec-8_source_side_caps`, `draw-11_vertical_label`, `draw-12_right_to_left`, `draw-13_sheet_pin_sides`, `draw-14_connector_inside`, `draw-1_ground_direction`, `draw-24_small_text`, `draw-28_label_off_wire`, `draw-2_supply_direction`, `draw-35_small_part_horizontal`, `draw-36_loop_and_stub_labels`, `draw-36_near_miss`, `draw-36_section_ladder`, `draw-37_note_without_leader`, `draw-38_leader_crossings`, `draw-3_off_grid`, `draw-40_carried_cluster`, `draw-41_pin_lead`, `draw-41_test_points`, `draw-42_touching_colours`, `draw-4_t_without_junction`, `draw-57_cells_in_a_row`, `draw-57_repeated_circuit`, `draw-59_bus_breakout_labels`, `draw-5_diagonal_wire`, `draw-6_doubled_wire`, `draw-7_wire_through_body`, `draw-8_vertical_fields`, `drv-14_fan_connector`, `drv-14_fan_header`, `drv-16_bootstrap`, `drv-17_led_resistor`, `drv-19_gate_resistor`, `drv-3_pwm_gate`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `drv-9_relay_flyback`, `eth-10_powered_device`, `eth-13_magnetics_ratings`, `eth-5_bob_smith`, `gnd-1_regulator_grounds`, `gnd-3_split_ground_joints`, `gnd-7_chassis_ground`, `gnd-7_two_bonds`, `hs-11_sideband`, `hs-13_source_side`, `hs-4_pair_asymmetry`, `i2c-17_address_straps`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-7_segments`, `io-11_gate_pulls`, `io-11_pulled_off`, `io-12_output_enables`, `io-14_floating_straps`, `io-1_drive_sources`, `io-3_enable_pulls`, `io-8_fet_switched_pull`, `io-9_bootloader_outputs`, `lay-12_solid_pads`, `lay-15_mounting_holes`, `lay-18_keepouts`, `lay-25_hot_neighbours`, `lay-4_split_power_plane`, `lay-4_two_ground_planes`, `lay-7_test_point_names`, `leak-1_rail_dividers`, `lib-10_exposed_pads`, `lib-4_pin_types`, `lib-5_pin_counts`, `lib-6_package_vs_footprint`, `logic-7_fan_tach`, `logic-7_mcu_open_drain_receiver`, `logic-7_open_drain`, `lvl-15_mosfet_on_fast_lines`, `lvl-8_shifted_ground`, `mem-1_sd_pull_ups`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-6_analog_on_digital_pin`, `mux-7_signal_on_two_pins`, `pas-20_commercial_passives`, `pas-32_stray_fields`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `rail-13_disabled_boost`, `rail-15_enable_levels`, `rail-16_soft_start_maximum`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-19_unfiltered_analog_supply`, `rail-24_open_enables`, `rail-5_unsourced_rail`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-14_signal_clamps`, `rate-15_inductor_saturation`, `rate-17_tantalum_and_electrolytic`, `rate-19_pd_vbus_ratings`, `rate-1_capacitor_voltage`, `rate-20_termination_fault`, `rate-2_resistor_power`, `rate-4_mosfet_vds`, `rf-5_front_end_controls`, `seq-3_card_supply`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-17_logic_supply`, `ser-1_uart_not_crossed`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-9_rs485_termination`, `short-12_pair_halves_tied`, `test-1_unconnected_pins`, `test-4_rail_test_points`, `test-5_bring_up_test_points`, `test-6_bring_up_nets`, `test-7_small_and_close_points`, `usb-14_hub_straps`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `usb-9_cc_tied`, `wire-12_two_scopes`, `wire-16_bus_members`, `wire-18_two_names`, `wire-3_dangling_labels`, `wire-4_sheet_pins`, `wire-6_global_on_one_sheet`, `wire-8_open_pins`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

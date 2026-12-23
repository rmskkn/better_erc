# `PIN-5` No overvoltage protection on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Power inputs except batteries, and the TVSs, zeners, load switches and eFuses on every net their supply gets to before a converter.

**What it catches.** A power input without a TVS, clamp or overvoltage-protection switch near the connector.

**Why it matters.** Inputs see more than their nominal voltage: inductive spikes when a cable is unplugged under load, hot-plug ringing (`PIN-14`), a wrong adapter, ESD, automotive load dump. The regulator behind the connector is usually rated with little margin above the highest normal input, and its silicon fails on the first spike over its absolute maximum.

**Example.** A 12 V vehicle input straight into a 40 V buck: an unsuppressed load dump (ISO 16750-2) rises far above 40 V for hundreds of milliseconds and destroys it. A TVS at the connector is the usual clamp; the cases where its values are wrong are `PIN-8` and `PIN-9`.

**How to check.** A power input is a battery, a barrel jack or a USB port (a Type-A receptacle left out) that no supply on the board feeds, or any other connector whose rail leads to a converter and that nothing on the board feeds. A rail that another board regulates, a second connector further along the same input, and the AC inputs of a diode bridge do not count. Any TVS or zener from one of the nets the supply gets to and a ground is enough, also behind the fuse, ferrite or series diode. So is a load switch or eFuse on them. A diode whose kind the symbol does not say, and a two-terminal part of no known class (a varistor, a spark gap), count as a clamp too. Whether the clamp fits the input is `PIN-8` and `PIN-9`.

**Fix.** A TVS whose standoff is above the input's maximum and whose clamp is below the protected part's absolute maximum (`PIN-8`, `PIN-9`); for slow overvoltage (a wrong adapter) an OVP switch or eFuse that disconnects.

**References.** SLVA862A §3.5 (overvoltage protection), §3.9 (surge protection); LM74700-Q1 §10.1.1.3 (selection of TVS diodes for 12 V battery protection); Wikipedia, Transient-voltage-suppression diode; ISO 7637-2 (road vehicles, electrical transient conduction along supply lines) and ISO 16750-2 (road vehicles, electrical loads: load dump), by title.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-5` reports on it.

### `pin-5_unclamped_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-5_unclamped_inputs](../../assets/schematics/pin-5_unclamped_inputs.svg#only-light){ width="2187" }
![The test schematic pin-5_unclamped_inputs](../../assets/schematics/pin-5_unclamped_inputs-dark.svg#only-dark){ width="2187" }
</div>

```text
  warning    PIN-5 #4zf     power comes in on J1.1 (Pin_1) (+12V_A) and reaches U1 with no TVS, clamp or overvoltage switch on the way
                            net +12V_A, pin J1.1
                            related: part U1
                            fix: a TVS from the input to ground at the connector, its standoff voltage above the highest input (PIN-8) and its clamping voltage below what the parts behind it stand (PIN-9)
  warning    PIN-5 #vz7     power comes in on J3.1 (+12V_C) and reaches U3 with no TVS, clamp or overvoltage switch on the way
                            net +12V_C, pin J3.1
                            related: part U3
                            fix: a TVS from the input to ground at the connector, its standoff voltage above the highest input (PIN-8) and its clamping voltage below what the parts behind it stand (PIN-9)
  warning    PIN-5 #xs4     power comes in on J23.1 (Pin_1) (+12V_N) and reaches U24 with no TVS, clamp or overvoltage switch on the way
                            net +12V_N, pin J23.1
                            related: part U24
                            fix: a TVS from the input to ground at the connector, its standoff voltage above the highest input (PIN-8) and its clamping voltage below what the parts behind it stand (PIN-9)
  warning    PIN-5 #dyz     power comes in on J2.A9 (VBUS) (+5V_USB) and reaches U2 with no TVS, clamp or overvoltage switch on the way
                            net +5V_USB, pin J2.A9
                            related: part U2
                            fix: a TVS from the input to ground at the connector, its standoff voltage above the highest input (PIN-8) and its clamping voltage below what the parts behind it stand (PIN-9)
```

PIN-5 also fires on the test schematics of other checks: `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-16_precision_tolerance`, `boot-8_waiting_hubs`, `clk-16_time_lost`, `conn-11_contact_current`, `conn-6_spare_contacts`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-4_power_leds`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-8_open_drain_pull_ups`, `dec-2_too_little_on_a_rail`, `dec-4_ferrite_beads`, `dec-6_bulk_capacitance`, `dec-9_bead_current`, `drv-11_body_diodes`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `eth-12_reset_before_clock`, `gnd-1_regulator_grounds`, `gnd-2_isolated_converters`, `hs-8_line_capacitance`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-19_segment_pull_ups_off`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_same_address_on_linked_board`, `io-17_pull_window`, `io-2_switch_selects`, `lay-25_hot_neighbours`, `leak-1_rail_dividers`, `leak-2_pins_into_other_domains`, `leak-4_closed_contacts`, `lib-4_pin_types`, `logic-4_total_current`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `mem-12_card_power`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-13_output_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-1_datasheet_kind`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-5_megohm_dividers`, `pin-10_polyfuse_hold`, `pin-11_fuse_above_contacts`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-17_reverse_switch_gates`, `pin-1_reversed_inputs`, `pin-2_fuse_inrush`, `pin-3_series_parts`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-12_usb_ports`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rail-9_usb_ports`, `rate-13_diode_ratings`, `rate-17_tantalum_and_electrolytic`, `rate-21_regulator_heat`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_shunt_power`, `rate-6_regulator_current`, `seq-2_enable_loops`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `short-5_fixture_short`, `short-9_forward_diodes`, `test-4_forty_rails`, `test-4_rail_test_points`, `usb-12_battery_devices`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`.

<!-- berc:generated-end -->

# `NAME-13` Power net name not in the `+<voltage>_<source or group>` form

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5` |

**Data it needs:** graph, rails.

<!-- berc:facts-end -->

**Looks at.** Net names, the power structure (`NET-5`).

**What it catches.** A power net that shares its voltage with another rail of the board and is not named `+<voltage>_<source or group>` with `V` as the decimal point (`+3V3_LDO`, `+3V3_BUCK`, `+1V8_REF`, `-5V_CP`). A board with a single rail of a voltage may keep the plain `+3V3`. An adjustable rail has no fixed voltage, so `+<name>_ADJ` (`+VIO_ADJ`) is accepted in its place.

**Why it matters.** At a power symbol the name is all the reader sees: the suffix tells two 3.3 V rails apart and says which regulator to look at; `VCC` or `V3V3` sends the reader to the power tree for every pin. House style (Roman, 31 Oct 2026); the [drawing guide](../../drawing-guide.md#power-net-names-voltage_source) has the forms.

**How to check.** Rails and their voltages from `NET-5`; group by voltage; in a group of two or more, each name must parse as sign, voltage with `V` as decimal point, `_`, and a suffix, or as sign, a name, and the suffix `_ADJ`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-13` reports on it.

### `name-13_power_net_form`

<div class="berc-sheet" markdown>
![The test schematic name-13_power_net_form](../../assets/schematics/name-13_power_net_form.svg#only-light){ width="525" }
![The test schematic name-13_power_net_form](../../assets/schematics/name-13_power_net_form-dark.svg#only-dark){ width="525" }
</div>

```text
  suggestion NAME-13 #hnc   +3V3 is one of 2 rails of 3.3 V, without its source in the name
                            net +3V3
                            fix: name it +<voltage>_<source or group>, like +3V3_LDO
```

NAME-13 also fires on the test schematics of other checks: `ana-17_ratiometric_sensors`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `conn-9_two_way_on_logic`, `dbg-10_crowded_rail`, `dbg-13_card_without_warning`, `dbg-20_stuck_bus`, `dbg-6_unmeasured_rails`, `dbg-9_switch_bypass`, `dec-1_no_decoupling`, `dec-2_too_little_on_a_rail`, `dec-4_ferrite_beads`, `dec-6_bulk_capacitance`, `dec-9_bead_current`, `drv-13_switched_ground`, `drv-14_fan_header`, `drv-20_on_resistance`, `drv-4_charge_pump_gates`, `drv-8_minimum_load`, `gnd-1_regulator_grounds`, `hs-13_source_side`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-19_segment_pull_ups_off`, `i2c-4_pull_up_to_signal`, `i2c-7_segments`, `leak-2_pins_into_other_domains`, `lvl-13_output_enables`, `lvl-2_low_output_levels`, `lvl-7_several_rails`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-15_capacitors_that_reverse`, `pas-17_stiff_capacitors`, `pas-22_resistor_drift`, `pas-27_array_neighbours`, `pas-29_inrush_bypass`, `pas-35_undamped_beads`, `pin-10_polyfuse_hold`, `pin-11_fuse_above_contacts`, `pin-15_fuse_voltage`, `pin-3_series_parts`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-14_power_good_pull_ups`, `rail-18_bluepill_regulator`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-1_unpowered_pins`, `rail-20_reference_inputs`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_diode_feed`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-13_diode_ratings`, `rate-26_electrolytic_life`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-3_shunt_power`, `rate-5_mosfet_heat`, `seq-2_enable_loops`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `ser-23_bus_ground`, `test-2_duplicate_test_points`, `test-4_forty_rails`, `test-4_rail_test_points`, `usb-12_battery_devices`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `wire-12_two_scopes`, `wire-2_similar_names`.

<!-- berc:generated-end -->

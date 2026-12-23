# `NAME-7` No nets found in strict mode: suggest `+xVy` power names and non-strict mode

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-5` |

**Data it needs:** graph, rails.

<!-- berc:facts-end -->

**Looks at.** Net names, the power structure (`NET-5`).

**What it catches.** A project where better_erc's strict power naming finds no rail with a voltage: no net name matches `+xVy` (`+3V3`, `+1V8`, `+12V0`).

**Why it matters.** better_erc's power structure is derived from names first. The default reads the whole power name grammar (`+3V3`, `VDD_1V8`, `+5V`, `3.3V`, `3P3V`, `-5V`, `VCC3V3`); strict mode (`PowerOptions::strict`) counts only names with a `+`, the integer volts, `V`, and the decimals (`+3V3`). Nets named `+V...`, `VCC`, `VDD` or `VBUS`, or carrying power pins or power symbols, still become rails but without a voltage. A project whose rails carry no voltage in their names gets no voltages at all, and every check that compares levels silently does nothing. The finding says why and what to change.

**Example.** A design with `+3.3V`, `+5V` and `VDD_1V8`: strict mode reads no voltage from any of them (`+5V` lacks the decimal digit, `+3.3V` uses a dot); the default reads all three. A design with only `VCC`, `VDD` and `VIO` gets rails without a voltage in either mode.

**How to check.** Run the strict detection; zero rails with a voltage is a finding, with the names that look like rails listed.

**Fix.** Rename rails to `+xVy` (`+3V3`, `+5V0`), or run in non-strict mode and check what it picked up.

**References.** better_erc `erc_analysis/src/power.rs` (`read_name`: the power name grammar; `Power::of`: names, power symbols, power pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-7` reports on it.

### `name-7_no_strict_power_names`

<div class="berc-sheet" markdown>
![The test schematic name-7_no_strict_power_names](../../assets/schematics/name-7_no_strict_power_names.svg#only-light){ width="771" }
![The test schematic name-7_no_strict_power_names](../../assets/schematics/name-7_no_strict_power_names-dark.svg#only-dark){ width="771" }
</div>

```text
  suggestion NAME-7 #zbx    no rail name reads as `+xVy` (+3.3V, +5V, VDD_1V8): strict mode finds no voltage; the full grammar reads 3 of 3
                            board name-7_no_strict_power_names
                            related: net +3.3V, net +5V, net VDD_1V8
                            power names = strict: `+`, volts, `V`, decimals (`+3V3`) (derived erc_analysis::power::read_name, strict)
                            fix: name rails `+3V3`, `+5V0`, or run in non-strict mode and check what it picked up
```

NAME-7 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-16_gain_resistor_range`, `ana-21_dc_return`, `ana-8_input_beyond_supply`, `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-7_gauge_sense_leg`, `bkf-11_vbus_on_rail`, `bom-15_lifecycle`, `bom-23_order_codes_differ`, `conn-11_contact_current`, `conn-12_connector_voltage`, `conn-13_mirrored_mezzanine`, `conn-13_usb_c_flipped`, `conn-6_spare_contacts`, `dec-12_reversed_polarized`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-32_free_text`, `draw-34_too_close`, `draw-3_off_grid`, `draw-40_bend_before_symbol`, `draw-40_power_sideways`, `draw-41_pin_lead`, `draw-42_touching_colours`, `draw-43_sentence_capitals`, `draw-44_section_gap`, `draw-45_section_row`, `draw-46_leader_aim`, `draw-47_long_list_item`, `draw-47_run_on_note`, `draw-7_wire_through_body`, `draw-9_text_overlap`, `drv-14_fan_header`, `drv-15_no_dead_time`, `drv-16_bootstrap`, `drv-4_charge_pump_gates`, `eth-10_powered_device`, `eth-13_magnetics_ratings`, `gnd-2_isolated_converters`, `gnd-7_chassis_ground`, `gnd-7_two_bonds`, `i2c-10_non_equal_pull_ups`, `i2c-1_no_pull_ups`, `i2c-2_multiple_pull_ups`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `lay-14_barrier_distance`, `lay-16_narrow_supply_tracks`, `lay-5_ground_stitching`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-31_mount_attribute`, `pas-10_hold_capacitors`, `pas-12_snubbers`, `pas-13_output_capacitors`, `pas-14_cold_electrolytics`, `pas-1_datasheet_kind`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-29_inrush_bypass`, `pas-30_ferrite_saturation`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-5_megohm_dividers`, `pas-6_timing_capacitors`, `pas-7_signal_capacitors`, `pas-9_singing_capacitors`, `pin-11_fuse_above_contacts`, `pin-13_series_diode`, `pin-15_fuse_voltage`, `pin-2_fuse_inrush`, `pin-7_fuse_load`, `rail-10_bootstrap_capacitors`, `rail-16_soft_start_and_timing`, `rail-16_soft_start_maximum`, `rail-17_open_mode_pins`, `rail-18_module_schematic`, `rail-24_open_enables`, `rail-5_zener_shunt`, `rate-10_led_current`, `rate-16_dc_bias`, `rate-17_tantalum_and_electrolytic`, `rate-22_zener_power`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-2_resistor_power`, `rate-30_film_slew`, `rate-3_shunt_power`, `rate-4_mosfet_vds`, `seq-4_soft_start`, `seq-5_bleeder`, `seq-6_hard_turn_on`, `short-10_clamped_rails`, `short-1_shunted_parts`, `short-8_ahead_of_the_fuse`, `usb-19_receptacle_variant`, `usb-5_device_bulk`, `usb-6_host_bulk`, `wire-10_hidden_power_pins`, `wire-13_passive_loads`, `wire-14_ground_pin_not_ground`.

<!-- berc:generated-end -->

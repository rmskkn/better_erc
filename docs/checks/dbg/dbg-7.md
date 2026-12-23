# `DBG-7` Suggest DNM pull-up and down on EN pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Enable pins (by name or `NET-7`), DNP flags.

**What it catches.** Enable pins of regulators, load switches and peripherals that are tied hard to a rail or driven from one place only, with no footprint to override the level.

**Why it matters.** At bring-up the first thing one wants is to power the board stage by stage: hold a regulator off to find which load shorts a rail, or force a switch on while the firmware that drives it does not exist yet. A pair of unpopulated pull-up and pull-down footprints does that with a dab of solder; without them it is a cut trace.

**Example.** A 1.8 V LDO whose EN is tied straight to its VIN: when the 1.8 V rail turns out shorted, the only way to tell whether the LDO or a load is at fault is lifting a pin.

**How to check.** Pins named `EN`, `ON`, `SHDN` and similar whose net is a rail directly, or a single driver, with no second resistor footprint on it. A pin left open with a permanent internal pull in the known-parts table (`erc_analysis/src/internal_pull.rs`: USB2514B PRTPWR/BC_EN, internal pull-down) is not reported; a driven or rail-tied pin of such a part still is.

**Fix.** Drive EN through a resistor (or from a GPIO with a pull, `IO-3`) and add a DNM resistor to the other level.

**References.** XJTAG DFT (pull resistors to define a default that a controller can override); the regulator's datasheet (EN thresholds and input current). Test schematic `dbg-7_internal_pull` (U1, U2).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-7` reports on it.

### `dbg-7_enable_pulls`

<div class="berc-sheet" markdown>
![The test schematic dbg-7_enable_pulls](../../assets/schematics/dbg-7_enable_pulls.svg#only-light){ width="2699" }
![The test schematic dbg-7_enable_pulls](../../assets/schematics/dbg-7_enable_pulls-dark.svg#only-dark){ width="2699" }
</div>

```text
  suggestion DBG-7 #tfg     U1.4 (EN) tied to +5V
                            net +5V, pin U1.4
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #b29     U2.4 (EN) pulled up by R1 with no footprint to pull it down
                            net /EN_U2, pin U2.4
                            related: part R1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #7pq     U3.4 (EN) driven by U5.3 (PA0) only
                            net /EN_U3, pin U3.4
                            related: pin U5.3
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
```

### `dbg-7_internal_pull`

<div class="berc-sheet" markdown>
![The test schematic dbg-7_internal_pull](../../assets/schematics/dbg-7_internal_pull.svg#only-light){ width="807" }
![The test schematic dbg-7_internal_pull](../../assets/schematics/dbg-7_internal_pull-dark.svg#only-dark){ width="807" }
</div>

```text
  suggestion DBG-7 #29y     U1.2 (PRTPWR2/BC_EN2) driven by J1.1 (Pin_1) only
                            net /PWR2_U1, pin U1.2
                            related: pin J1.1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #19e     U2.1 (PRTPWR1/BC_EN1) left with no pull either way
                            net unconnected-(U2-PRTPWR1{slash}BC_EN1-Pad1), pin U2.1
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
  suggestion DBG-7 #2gz     U2.2 (PRTPWR2/BC_EN2) left with no pull either way
                            net unconnected-(U2-PRTPWR2{slash}BC_EN2-Pad2), pin U2.2
                            fix: drive EN through a resistor (or from a GPIO with a pull) and add a DNM resistor to the other level
```

DBG-7 also fires on the test schematics of other checks: `ana-2_clock_beside_analog`, `bat-3_load_on_battery`, `bat-6_low_lockout`, `bkf-11_vbus_on_rail`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `bom-23_order_codes_differ`, `boot-2_shared_straps`, `clk-12_driven_crystal_pin`, `clk-13_oscillator_enable`, `clk-18_clock_fan_out`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-15_builds`, `dbg-20_stuck_bus`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-9_switch_bypass`, `dec-2_too_little_on_a_rail`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-40_signal_branch`, `draw-56_whole_part`, `draw-56_wire_would_do`, `drv-5_inverter_gate_resistor`, `drv-8_minimum_load`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-6_ref_clk_direction`, `eth-9_phy_crystal_tolerance`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-19_segment_pull_ups_off`, `i2c-22_several_masters`, `i2c-5_address_collision`, `i2c-7_segments`, `io-3_enable_pulls`, `io-9_bootloader_outputs`, `leak-2_pins_into_other_domains`, `lib-16_pins_and_pads`, `lib-1_pin_names`, `lib-4_pin_types`, `logic-3_fan_out`, `logic-5_waiting_controllers`, `logic-8_polarity`, `lvl-13_output_enables`, `lvl-3_dead_weight_translators`, `lvl-8_shifted_ground`, `mem-12_card_power`, `pas-11_class_3_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-1_datasheet_kind`, `pas-22_resistor_drift`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-5_megohm_dividers`, `pas-8_vibration`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-1_reversed_inputs`, `pin-3_unprotected_outputs`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-7_fuse_load`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-24_open_enables`, `rail-25_usb_ports`, `rail-26_slow_rectifiers`, `rail-4_fixed_output`, `rail-6_current_limit`, `rate-19_pd_vbus_ratings`, `rate-28_inductor_heating`, `rate-30_film_slew`, `rf-3_dc_blocks`, `rf-5_front_end_controls`, `rf-8_dc_feeds`, `seq-2_enable_loops`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-21_modem_lines`, `short-11_output_conflict`, `short-2_name_collision`, `short-6_logic_driven_names`, `test-4_bootstrap_nodes`, `test-4_forty_rails`, `test-6_bring_up_nets`, `usb-14_hub_straps`, `usb-17_id_pin`, `usb-20_dead_battery`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-8_cc_role`, `wire-2_similar_names`.

<!-- berc:generated-end -->

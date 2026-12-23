# `PIN-1` No reverse polarity protection on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Power inputs (connector and battery pins on rails), the parts in series with them, the transistor in their return and the diodes to ground behind their fuse.

**What it catches.** A supply that enters the board on a connector a person can wire or plug the wrong way round (terminal block, barrel jack, battery holder, pin header) and reaches the first regulator or load with no series diode, PMOS, ideal-diode controller or eFuse with reverse blocking in between.

**Why it matters.** Reversed, every IC on the rail sees its ground above its supply: the ESD and body diodes of the regulator conduct and the only current limit is the source. Electrolytic and tantalum capacitors on the input are reverse biased and can vent. One swapped field wire destroys the board.

**Example.** A 24 V terminal-block input wired straight to a buck regulator and a 100 µF electrolytic. Swapped on site, the regulator's VIN-to-GND diode carries the supply's full short-circuit current and the capacitor sees −24 V. A coin cell holder wired straight to an MCU's VBAT pin is the small version of the same mistake.

**How to check.** A power input is a battery, a barrel jack or a USB port (a Type-A receptacle left out) that no supply on the board feeds, or any other connector whose rail leads to a converter and that nothing on the board feeds. A rail that another board regulates, a second connector further along the same input, and the AC inputs of a diode bridge do not count. From the input, follow the current of a reversed supply through fuses, ferrites, inductors and resistors up to 100 Ω, switches and jumpers. A diode blocks it. A MOSFET blocks it when its body diode points away from the connector; one drawn the wrong way round does not. Reaching a supply pin is a finding, unless an N-channel MOSFET in the return, its body diode pointing away from ground, is held on by the input itself, or the pin sits behind a fuse that a diode from ground behind it opens. A load in front of that fuse is still reported. The return may reach ground through a fuse, a ferrite or a shunt of up to 1 Ω (a chosen value). The controller that drives the gate of a blocking MOSFET (LM74700-Q1, LTC4359) is part of the protection and not a load. A load switch or eFuse is taken as protection, because the part data does not say whether it blocks reverse voltage. Connectors whose contacts a standard places (USB, HDMI, RJ45, card, FPC, coaxial) are left out, and so is a connector without a pin on a ground. A keyed connector with a cable made for it is reported: waive it.

**Fix.** A series Schottky for small currents; a PMOS (or a low-side NMOS) for anything over about an ampere (`PIN-13`, `PIN-17`); an ideal-diode controller (LM74700-Q1 class) or an eFuse with reverse protection where the drop or the dissipation matters.

**References.** SLVA139 (Figures 1-3: diode, NMOS, PMOS); SLVAE57 §2 (reverse battery protection), §4 (with MOSFETs); SLVA862A §3.8 (input reverse polarity protection).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PIN-1` reports on it.

### `pin-1_reversed_inputs`

<div class="berc-sheet" markdown>
![The test schematic pin-1_reversed_inputs](../../assets/schematics/pin-1_reversed_inputs.svg#only-light){ width="2176" }
![The test schematic pin-1_reversed_inputs](../../assets/schematics/pin-1_reversed_inputs-dark.svg#only-dark){ width="2176" }
</div>

```text
  warning    PIN-1 #nk0     power comes in on J1.1 (Pin_1) (+12V_A) and reaches U1 with nothing that blocks a reversed supply
                            net +12V_A, pin J1.1
                            related: part U1
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #09c     power comes in on J2.1 (Pin_1) (+12V_B) and reaches U2 through F1 with nothing that blocks a reversed supply
                            net +12V_B, pin J2.1
                            related: part F1, part U2
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #xrg     power comes in on J3.1 (Pin_1) (+12V_C) and reaches U3 through Q1 with nothing that blocks a reversed supply
                            net +12V_C, pin J3.1
                            related: part Q1, part U3
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #q9e     power comes in on J20.1 (Pin_1) (+12V_K) and reaches U21 with nothing that blocks a reversed supply
                            net +12V_K, pin J20.1
                            related: part U21
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #stn     power comes in on J21.1 (Pin_1) (+12V_M) and reaches U22 with nothing that blocks a reversed supply
                            net +12V_M, pin J21.1
                            related: part U22
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #k9w     power comes in on J22.1 (Pin_1) (+12V_N) and reaches U23 with nothing that blocks a reversed supply
                            net +12V_N, pin J22.1
                            related: part U23
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
  warning    PIN-1 #p0k     power comes in on BT1.1 (+) (+VBAT) and reaches U9 with nothing that blocks a reversed supply
                            net +VBAT, pin BT1.1
                            related: part U9
                            fix: a series Schottky diode for small currents, a P-channel MOSFET or an ideal-diode controller for larger ones, or an eFuse with reverse blocking
```

PIN-1 also fires on the test schematics of other checks: `bat-1_bare_cells`, `bat-2_thermistor_pins`, `bat-3_load_on_battery`, `bat-4_primary_cells`, `bat-5_battery_polarity`, `bat-6_low_lockout`, `bat-7_gauge_sense_leg`, `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `bkf-4_live_output`, `bkf-5_ldo_live_output`, `bom-16_precision_tolerance`, `boot-8_waiting_hubs`, `clk-16_rtc_without_crystal`, `clk-16_time_lost`, `conn-11_contact_current`, `conn-6_spare_contacts`, `conn-9_two_way_on_logic`, `dbg-13_watched_input`, `dbg-4_power_leds`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-7_enable_pulls`, `dbg-8_open_drain_pull_ups`, `dbg-9_switch_bypass`, `dec-2_too_little_on_a_rail`, `dec-4_ferrite_beads`, `dec-6_bulk_capacitance`, `dec-9_bead_current`, `drv-11_body_diodes`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `drv-8_minimum_load`, `eth-12_reset_before_clock`, `gnd-1_regulator_grounds`, `gnd-2_isolated_converters`, `i2c-1_pull_ups_on_linked_board`, `i2c-5_same_address_on_linked_board`, `io-17_pull_window`, `io-2_switch_selects`, `lay-25_hot_neighbours`, `leak-1_rail_dividers`, `leak-4_closed_contacts`, `leak-5_battery_leds`, `leak-7_battery_dividers`, `lib-4_pin_types`, `logic-4_total_current`, `logic-5_waiting_controllers`, `logic-6_pin_currents`, `lvl-13_output_enables`, `lvl-7_several_rails`, `lvl-8_shifted_ground`, `mem-12_card_power`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-13_output_capacitors`, `pas-15_capacitors_that_reverse`, `pas-16_ceramic_bulk`, `pas-17_stiff_capacitors`, `pas-1_datasheet_kind`, `pas-21_barrier_without_mains`, `pas-21_unrated_safety_capacitors`, `pas-22_resistor_drift`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-27_array_neighbours`, `pas-2_set_pin_leakage`, `pas-30_ferrite_saturation`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-34_beads_as_inductors`, `pas-35_undamped_beads`, `pas-38_dcr_sensing`, `pas-39_thermal_ageing`, `pas-3_soft_start_leakage`, `pas-40_mixed_grades`, `pas-41_wasted_precision`, `pas-5_megohm_dividers`, `pin-10_polyfuse_hold`, `pin-11_fuse_above_contacts`, `pin-12_joined_sources`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-2_fuse_inrush`, `pin-4_unfused_inputs`, `pin-5_unclamped_inputs`, `pin-6_unfiltered_inputs`, `pin-7_fuse_load`, `pin-8_tvs_standoff`, `pin-9_tvs_clamp`, `rail-11_feedback_sense_point`, `rail-12_on_time_and_duty`, `rail-13_disabled_boost`, `rail-14_power_good_pull_ups`, `rail-15_enable_levels`, `rail-17_open_mode_pins`, `rail-18_bluepill_regulator`, `rail-18_parallel_regulators`, `rail-19_unfiltered_analog_supply`, `rail-20_reference_inputs`, `rail-21_derated_output_caps`, `rail-22_inductor_values`, `rail-23_sibling_voltages`, `rail-24_open_enables`, `rail-25_low_input`, `rail-26_slow_rectifiers`, `rail-2_divider_output`, `rail-3_wrong_voltage_names`, `rail-4_fixed_output`, `rail-5_unsourced_rail`, `rail-7_feedback_dividers`, `rail-8_output_capacitors`, `rail-9_no_headroom`, `rate-17_tantalum_and_electrolytic`, `rate-21_regulator_heat`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-29_zero_ohm_current`, `rate-30_film_slew`, `rate-3_shunt_power`, `rate-6_regulator_current`, `seq-2_enable_loops`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `seq-7_supply_order`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `short-10_clamped_rails`, `short-5_fixture_short`, `short-8_ahead_of_the_fuse`, `short-9_forward_diodes`, `test-4_rail_test_points`, `usb-8_cc_role`.

<!-- berc:generated-end -->

# `DEC-7` Fewer decoupling capacitors than power pins

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails, values.

<!-- berc:facts-end -->

**Looks at.** Power pins per part and rail, capacitors on that rail.

**What it catches.** A part with N power-input pins on one rail and fewer than N small capacitors on that rail, when the part's datasheet (or the default rule) wants one per pin.

**Why it matters.** A shared capacitor serves one pin well and the others through trace inductance; high-pin-count parts (MCUs, FPGAs, hubs) have their supply pins around the package so each edge of the die needs its own local charge. Too few capacitors is the most common sign of a symbol whose power pins were drawn stacked and decoupled as one.

**Example.** An STM32F4 in LQFP100 with its VDD/VSS pairs on all four sides of the package, and four 100 nF on `+3V3` shared with a flash chip and a CAN transceiver: fewer capacitors than the MCU's supply pairs alone. AN4488 §8.3 asks one 100 nF per supply pair.

**How to check.** Count power-input pins per part per rail and the capacitors of ≤ 1 µF on that rail; capacitors already counted for another part on the same rail reduce the pool. A part gets the capacitors on its own sheet first, then those left over on other sheets. A reference pin (`VREF_A` of a translator) and a contact of an analog switch are no supply pins. Report the deficit.

Two kinds of capacitor count for one part only. A capacitor between two of a part's power pins on two rails counts for that part on both: an inverting regulator's input capacitor runs from VIN to its GND pin on the negative output. A regulator also counts the non-polarized capacitors above 1 µF on its input, the ceramic input capacitors its datasheet asks for, shared among the regulators on that rail. A finding names the capacitors on the rail that did not count and why: larger than 1 µF, polarized, or counted for another regulator.

**Fix.** One capacitor per power pin, placed at the pin.

**References.** AN4488 §8.3; AN2586 §6.4; MT-101 "Localized high frequency decoupling recommendations".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DEC-7"]`, or for one run with `--set DEC-7.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DEC-7.max_decoupling` | 0.000001 F | the largest capacitor counted as a pin's local decoupling |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-7` reports on it.

### `dec-7_caps_per_pin`

<div class="berc-sheet" markdown>
![The test schematic dec-7_caps_per_pin](../../assets/schematics/dec-7_caps_per_pin.svg#only-light){ width="2706" }
![The test schematic dec-7_caps_per_pin](../../assets/schematics/dec-7_caps_per_pin-dark.svg#only-dark){ width="2706" }
</div>

```text
  warning    DEC-7 #d6k     U1 has 4 power pins on +3V3 (U1.1 (VDD), U1.2 (VDD), U1.3 (VDD) and U1.4 (VDD)) and 2 of the 4 capacitors of at most 1 µF are left for it after U2 and U3
                            net +3V3, part U1
                            related: part U2, part U3, pin U1.1, pin U1.2, pin U1.3, pin U1.4
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

### `dec-7_caps_per_sheet`

<div class="berc-sheet" markdown>
![The test schematic dec-7_caps_per_sheet](../../assets/schematics/dec-7_caps_per_sheet.svg#only-light){ width="1291" }
![The test schematic dec-7_caps_per_sheet](../../assets/schematics/dec-7_caps_per_sheet-dark.svg#only-dark){ width="1291" }
</div>

```text
  warning    DEC-7 #04h     U1 has 1 power pin on +3V3 (U1.1 (VDD)) and 0 of the 2 capacitors of at most 1 µF are left for it after U2
                            net +3V3, part U1
                            related: part U2, pin U1.1
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

### `dec-7_regulator_caps`

<div class="berc-sheet" markdown>
![The test schematic dec-7_regulator_caps](../../assets/schematics/dec-7_regulator_caps.svg#only-light){ width="704" }
![The test schematic dec-7_regulator_caps](../../assets/schematics/dec-7_regulator_caps-dark.svg#only-dark){ width="704" }
</div>

```text
  warning    DEC-7 #dm6     U2 has 1 power pin on +12V (U2.1 (VIN)) and there are no capacitors of at most 1 µF on it; C4 is not counted: polarized
                            net +12V, part U2
                            related: part C4, pin U2.1
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
  warning    DEC-7 #cjb     U3 has 2 power pins on +3V3 (U3.1 (VDD) and U3.2 (VDDA)) and 1 of the 1 capacitors of at most 1 µF serve it; C6 is not counted: above 1 µF
                            net +3V3, part U3
                            related: part C6, pin U3.1, pin U3.2
                            max_decoupling = 1 µF (derived DEC-7 default)
                            fix: one capacitor per power pin, placed at the pin
```

DEC-7 also fires on the test schematics of other checks: `conn-10_few_grounds`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dec-2_too_little_on_a_rail`, `drv-5_inverter_gate_resistor`, `drv-7_half_bridge_snubber`, `eth-3_mdio_pull_up`, `eth-8_pair_order`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-2_isolated_converters`, `gnd-3_split_ground_joints`, `gnd-5_parts_across_barrier`, `hs-16_clock_outputs`, `hs-3_buffered_clock`, `hs-7_usb_dp_dm_swapped`, `i2c-21_bus_capacitance`, `i2c-4_pull_up_to_signal`, `i2c-6_coarse_connectors`, `i2c-8_weak_pull_ups`, `lay-17_far_capacitor`, `mem-10_ddr_reset_cke`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-2_byte_lanes`, `mem-3_clk_and_detect_pulls`, `mem-8_ddr_zq`, `mem-9_vref_vtt`, `pas-15_capacitors_that_reverse`, `pas-26_wirewound`, `pas-31_core_loss`, `pas-32_stray_fields`, `pas-36_choke_for_a_slow_bus`, `pas-39_thermal_ageing`, `pas-4_backup_leakage`, `pas-6_timing_capacitors`, `pin-2_fuse_inrush`, `pin-3_unprotected_outputs`, `pin-6_unfiltered_inputs`, `rail-18_module_schematic`, `rail-19_unfiltered_analog_supply`, `rail-20_reference_inputs`, `rail-6_current_limit`, `rate-17_tantalum_and_electrolytic`, `rate-19_pd_vbus_ratings`, `rate-25_ripple_current`, `rate-26_electrolytic_life`, `rate-27_resistor_pulses`, `rate-28_inductor_heating`, `rate-30_film_slew`, `seq-3_card_supply`, `seq-4_soft_start`, `seq-8_reset_by_rc`, `seq-9_switched_supplies`, `ser-10_rs485_idle_bias`, `ser-11_rs485_enable_pulls`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-25_termination_without_power`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-6_logic_driven_names`, `test-1_unconnected_pins`, `test-4_bootstrap_nodes`, `usb-12_battery_devices`, `usb-5_device_bulk`, `usb-6_host_bulk`.

<!-- berc:generated-end -->

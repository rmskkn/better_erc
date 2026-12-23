# `RAIL-1` Power input pins of parts not powered

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Pin types (power in), power structure.

**What it catches.** A pin typed power input (VDD, VCC, VIN, AVDD) on a net that is not a power rail: a net with only that pin, a signal net, or a net no power source reaches.

**Why it matters.** The part is dead, or half alive through its IO clamp diodes (the back-powering of `BKF`). Hidden power pins, a renamed rail label and a multi-unit symbol whose power unit was never placed are the usual ways it happens; the sheet looks complete.

**Example.** A quad op-amp drawn as four units A-D with the power pins in unit E, which nobody placed: V+ and V− exist only in the library, the netlist has them on auto-named single-pin nets.

**How to check.** For each power-input pin, its net must be a rail of the power structure (`NET-5`); report single-pin nets and nets without a source (`RAIL-5`) separately so the message says which. A regulator's bootstrap pin (`BST`, `CBOOT`) is left out: some libraries type it a power input, yet its net is no rail.

**Fix.** Wire the pin to its rail; place the power unit; make hidden power pins visible in the library.

**References.** KiCad ERC "Power pins and power flags" (KiCad's own check, and why a PWR_FLAG silences it).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-1"]`, or for one run with `--set RAIL-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-1.max_feed` | 100 Ω | the largest series resistor that still feeds a rail (an RC filter, a shunt) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-1` reports on it.

### `rail-1_unpowered_pins`

<div class="berc-sheet" markdown>
![The test schematic rail-1_unpowered_pins](../../assets/schematics/rail-1_unpowered_pins.svg#only-light){ width="2505" }
![The test schematic rail-1_unpowered_pins](../../assets/schematics/rail-1_unpowered_pins-dark.svg#only-dark){ width="2505" }
</div>

```text
  error      RAIL-1 #t6n    power pin U4.1 (V+) on +3V3_OPA, which joins nothing else: the part is not powered
                            net +3V3_OPA, part U4
                            related: pin U4.1
                            fix: wire the pin to its rail; place the power unit of a multi-unit symbol; make hidden power pins visible in the library
  error      RAIL-1 #7ye    power pins U3.1 (VCC) are on /VDD_EN, which is a signal, not a rail
                            net /VDD_EN, part U3
                            related: pin U3.1
                            fix: wire the pins to their rail, or rename the net if it is one
  error      RAIL-1 #c07    power pin U2.1 (VCC) connected to nothing: the part is not powered
                            net unconnected-(U2-VCC-Pad1), part U2
                            related: pin U2.1
                            fix: wire the pin to its rail; place the power unit of a multi-unit symbol; make hidden power pins visible in the library
```

RAIL-1 also fires on the test schematics of other checks: `ana-26_switch_supply`, `ana-6_common_mode_range`, `ana-7_output_swing`, `ana-8_input_beyond_supply`, `bkf-11_vbus_on_rail`, `bom-15_lifecycle`, `bom-23_order_codes_differ`, `conn-1_bare_lines`, `conn-9_two_way_on_logic`, `dec-13_set_resistors`, `draw-12_right_to_left`, `draw-24_small_text`, `draw-26_calculation_noted`, `draw-26_no_calculation`, `draw-40_signal_branch`, `drv-10_gate_rating`, `drv-18_led_forward_voltage`, `drv-19_gate_resistor`, `drv-1_gate_threshold`, `drv-3_pwm_gate`, `hs-10_pair_polarity`, `hs-13_source_side`, `hs-8_line_capacitance`, `io-11_gate_pulls`, `io-16_adc_alternate_unlabeled`, `io-16_pull_up_and_down`, `io-6_touch_inputs`, `lib-13_units_disagree`, `lib-14_unplaced_units`, `lib-15_no_power_pins`, `lib-16_pins_and_pads`, `lib-18_mirrored_footprint`, `lib-19_hidden_pins`, `lib-1_pin_names`, `lib-31_mount_attribute`, `lvl-10_high_output_levels`, `lvl-2_low_output_levels`, `mem-7_uhs_on_fixed_supply`, `name-11_negative_rail_names`, `pas-12_snubbers`, `rate-11_supply_range`, `rate-12_regulator_input`, `rate-22_zener_power`, `ser-17_logic_supply`, `ser-1_uart_not_crossed`, `short-6_sense_nets`, `usb-10_plug_rd`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-4_shield`, `usb-6_host_bulk`, `usb-9_cc_tied`, `wire-10_hidden_power_pins`, `wire-11_unnamed_nets`, `wire-13_passive_loads`, `wire-1_single_pin_nets`, `wire-5_stacked_pin`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

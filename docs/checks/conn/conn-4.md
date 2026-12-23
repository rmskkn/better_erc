# `CONN-4` Connector without a ground pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on NET-5 |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Connector pins, ground nets.

**What it catches.** A connector carrying signals or power with no pin on a ground net.

**Why it matters.** Every signal current needs a return path. Without a ground pin the return takes whatever path is left: the shield, the mains earth of two power supplies, the USB cable of the laptop that is also plugged in. The loop is large, the ground offset is undefined, and single-ended signals are read against a reference that moves. Even differential buses need it: CAN and RS-485 receivers have a limited common-mode range, and the 0 V wire is what keeps the nodes inside it.

**Example.** A CAN node with a 2-pin terminal for CAN_H and CAN_L only, on a machine where the nodes are powered from different supplies: the common mode drifts by volts as motors start, and the node drops off the bus. The de facto DE-9 pinout carries CAN_GND on pin 3 for this reason.

**How to check.** A connector (by designator class) whose pins carry nets but none of them a ground (`NET-5`); connectors that are isolated by design (relay contacts, a photo-MOS output, an isolated sensor input) are waived.

**Fix.** A ground pin next to the signals; for a differential bus the reference ground of the transceiver, or a documented reason why the other end provides it.

**References.** Wikipedia, CAN bus "Layers" (DE-9 pin 3 GND, the 0 V rail); Ott chapter 3 (grounding, §3.4 ground loops); Johnson & Graham §9.1 (return current through connector pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-4` reports on it.

### `conn-4_no_ground`

<div class="berc-sheet" markdown>
![The test schematic conn-4_no_ground](../../assets/schematics/conn-4_no_ground.svg#only-light){ width="2503" }
![The test schematic conn-4_no_ground](../../assets/schematics/conn-4_no_ground-dark.svg#only-dark){ width="2503" }
</div>

```text
  warning    CONN-4 #c9j    connector J1 carries /CAN1_H, /CAN1_L and no ground: the return current takes whatever path is left (a shield, another cable, mains earth)
                            part J1
                            related: net /CAN1_H, net /CAN1_L
                            fix: a ground pin next to the signals; for a differential bus the transceiver's reference ground, or a documented reason why the other end provides it
```

CONN-4 also fires on the test schematics of other checks: `ana-10_opamp_feedback`, `ana-11_unused_channels`, `ana-15_shunt_range`, `ana-16_gain_resistor_range`, `ana-22_bias_divider_caps`, `ana-5_reference_divider`, `bom-16_precision_tolerance`, `boot-1_floating_boot_pin`, `conn-11_contact_current`, `dbg-7_internal_pull`, `draw-52_label_islands`, `draw-56_whole_part`, `drv-13_switched_ground`, `drv-14_fan_connector`, `drv-19_gate_resistor`, `drv-21_gate_near_threshold`, `drv-3_pwm_gate`, `drv-7_filter_inductors`, `drv-7_half_bridge_snubber`, `eth-13_magnetics_ratings`, `eth-5_bob_smith`, `eth-7_led_straps`, `i2c-14_push_pull_translator`, `io-16_high_rail_divider`, `io-2_switch_selects`, `lay-12_solid_pads`, `lib-16_pins_and_pads`, `lib-7_hidden_reset_function`, `lvl-12_direction_pins`, `lvl-13_output_enables`, `lvl-14_channel_directions`, `lvl-5_one_way_signals`, `lvl-8_shifted_ground`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `name-11_negative_rail_names`, `pas-10_hold_capacitors`, `pas-14_cold_electrolytics`, `pas-15_capacitors_that_reverse`, `pas-18_resistors_in_sulfur`, `pas-20_commercial_passives`, `pas-25_shunt_technology`, `pas-26_wirewound`, `pas-29_inrush_bypass`, `pas-5_megohm_dividers`, `rail-15_enable_levels`, `rail-4_fixed_output`, `rate-23_optocoupler_drive`, `rate-3_shunt_power`, `short-12_pair_halves_tied`, `short-5_supply_pins_swapped`, `short-7_shorted_ios`, `test-8_pogo_needles`, `usb-20_dead_battery`.

<!-- berc:generated-end -->

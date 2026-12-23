# `DEC-10` Bypass capacitor on the IC's power pin but not on the rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Nets with only passives and power pins.

**What it catches.** A net that holds only power-input pins and capacitors (often one pin and one capacitor), with no regulator output, connector, switch or series part bringing power in.

**Why it matters.** The schematic looks complete at the IC: a supply pin with its 100 nF to ground. But the net name was mistyped or the label never joins the rail, so the IC is unpowered. A normal ERC is satisfied, because a power input "driven" by a capacitor's passive pin passes the pin-type matrix in most tools.

**Example.** The net `+5VA` joins the V+ pins of two TLV9004 op-amps and their two capacitors, and has no source in the schematic or on the PCB; the tracks join the four pads to each other only. All eight analog channels read garbage, and the op-amp inputs are back-powered through the IO pins' ESD diodes, until a rework adds the feed from the 5 V rail. (`RAIL-5` catches the same board from the rail side.)

**How to check.** Every net whose members are power-input pins and capacitor pins only (the capacitors' other pins on ground) is a finding.

**Fix.** Connect the net to its rail (label, ferrite or 0 Ω as intended).

**References.** MT-101 for what the capacitor is for.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DEC-10` reports on it.

### `dec-10_unsourced_bypass`

<div class="berc-sheet" markdown>
![The test schematic dec-10_unsourced_bypass](../../assets/schematics/dec-10_unsourced_bypass.svg#only-light){ width="2354" }
![The test schematic dec-10_unsourced_bypass](../../assets/schematics/dec-10_unsourced_bypass-dark.svg#only-dark){ width="2354" }
</div>

```text
  error      DEC-10 #w8q    +5V0_FLT holds only power pins (U1.1 (V+) and U2.1 (V+)) and capacitors to ground (C1 and C2): nothing brings power in
                            net +5V0_FLT
                            related: part C1, part C2, pin U1.1, pin U2.1
                            fix: connect the net to its rail (a label, a ferrite or a 0 Ω as intended)
```

DEC-10 also fires on the test schematics of other checks: `conn-10_few_grounds`, `conn-4_no_ground`, `conn-8_micro_hdmi_pinout`, `dec-7_regulator_caps`, `draw-15_distant_decoupling`, `draw-56_whole_part`, `eth-10_powered_device`, `hs-13_source_side`, `hs-15_mipi_lane_parts`, `hs-7_usb_dp_dm_swapped`, `hs-9_choke_on_lanes`, `lay-17_far_capacitor`, `mem-10_ddr_reset_cke`, `mem-2_byte_lanes`, `rail-5_unsourced_rail`, `rate-16_dc_bias`, `seq-3_card_supply`, `ser-10_rs485_idle_bias`, `ser-12_swapped_bus_lines`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-15_can_mode_pins`, `ser-16_can_fd_data_rate`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-23_bus_ground`, `ser-24_unit_loads`, `ser-3_can_termination_switch`, `ser-4_lvds_termination`, `ser-8_flow_control_not_crossed`, `ser-9_rs485_termination`, `short-6_logic_driven_names`.

<!-- berc:generated-end -->

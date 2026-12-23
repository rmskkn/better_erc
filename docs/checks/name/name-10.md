# `NAME-10` Active-low signal without a marker in its name

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (`NET-7` for pins whose names carry no marker |

**Data it needs:** graph.

<!-- berc:facts-end -->

**Looks at.** Active-low pins (overbar or `n`/`#` in the pin name, or `NET-7`), net names.

**What it catches.** A net that connects to active-low pins (`~{RESET}`, `nCS`, `OE#`) whose own name has no active-low marker: `HUB_RESET`, `FLASH_CS`.

**Why it matters.** The net name is what the firmware engineer reads; `HUB_RESET` invites "drive high to reset". It is also what `LOGIC-8` checks for polarity mismatches: a net with no marker cannot be checked.

**Example.** A hub's active-low reset net is named `~RESET`, so the name alone says that the firmware drives it high to run the hub. A net `RESET` on the same pin would read the other way.

**How to check.** Nets on at least one pin with an active-low name, whose net name has no marker in any of the project's styles (`NAME-1`).

**Fix.** Add the project's marker to the net name.

**References.** Wikipedia, Logic level (active-low notations); KiCad Eeschema "Text markup" (`~{...}` overbar); catalogue `LOGIC-8`.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-10` reports on it.

### `name-10_active_low_unmarked`

<div class="berc-sheet" markdown>
![The test schematic name-10_active_low_unmarked](../../assets/schematics/name-10_active_low_unmarked.svg#only-light){ width="1522" }
![The test schematic name-10_active_low_unmarked](../../assets/schematics/name-10_active_low_unmarked-dark.svg#only-dark){ width="1522" }
</div>

```text
  suggestion NAME-10 #1kq   /EXP_OE goes to active-low U3.1 (OE) but its name does not say so
                            net /EXP_OE, pin U3.1
                            fix: add the project's active-low marker to the net name (NAME-1)
  suggestion NAME-10 #d9x   /FLASH_CS goes to active-low U2.1 (~{CS}) but its name does not say so
                            net /FLASH_CS, pin U2.1
                            fix: add the project's active-low marker to the net name (NAME-1)
  suggestion NAME-10 #vrz   /HUB_RESET goes to active-low U1.1 (~{RESET}) but its name does not say so
                            net /HUB_RESET, pin U1.1
                            fix: add the project's active-low marker to the net name (NAME-1)
```

NAME-10 also fires on the test schematics of other checks: `ana-18_cable_filters`, `ana-2_clock_beside_analog`, `bkf-1_switched_domain`, `bkf-7_fed_through_signals`, `bkf-9_driven_while_off`, `boot-10_fpga_configuration_pins`, `boot-3_wrong_boot_level`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `clk-13_oscillator_enable`, `clk-14_push_pull_reset`, `clk-15_shared_reset`, `clk-17_watchdog_wired_hard`, `clk-5_reset_pull_ups`, `clk-7_reset_capacitors`, `conn-15_debug_pinouts`, `conn-3_one_way_on_bus`, `dbg-20_stuck_bus`, `dbg-5_silent_flags`, `dbg-6_unmeasured_rails`, `dbg-8_open_drain_pull_ups`, `drv-15_no_dead_time`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `eth-6_ref_clk_direction`, `eth-7_led_straps`, `hs-11_sideband`, `hs-3_buffered_clock`, `io-12_output_enables`, `io-15_no_connect_flag`, `io-15_open_drain_flags`, `io-2_switch_selects`, `io-3_enable_pulls`, `leak-2_pins_into_other_domains`, `lib-10_exposed_pads`, `lib-4_pin_types`, `logic-2_two_controllers`, `logic-5_waiting_controllers`, `logic-8_polarity`, `mem-10_ddr_reset_cke`, `mem-2_byte_lanes`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `mux-4_reset_pin_as_gpio`, `rate-20_termination_fault`, `rf-1_tuning_network`, `seq-8_reset_by_rc`, `ser-11_rs485_enable_pulls`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-21_modem_lines`, `ser-23_bus_ground`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-8_flow_control_not_crossed`, `test-6_bring_up_nets`, `usb-3_sbu_pull_downs`, `wire-9_flagged_required_pins`.

<!-- berc:generated-end -->

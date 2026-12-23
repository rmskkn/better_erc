# `TEST-5` Bring-up bus (UART, I2C, SPI, SWD) without test points

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-4` (`NET-12` for pins named by port only |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Bus nets (by pin names, `NET-4`, `NET-12`), test points, connectors with their kind and pad pitch.

**What it catches.** The lines of a bus used at bring-up (a console UART, I2C, SPI, SWD) with no test point and no header pin.

**Why it matters.** These are the lines one probes in the first hours: is the console sending, does the sensor ACK, does the flash answer. With test points a logic analyser or a probe connects without soldering; on a production fixture the same pads flash the firmware (SWD) and read the self-test result (UART). `DBG-18` is the same question from the debug side.

**Example.** A board brings SWDIO and SWCLK to two test points besides its connector, so a probe or a fixture reaches them without soldering. Without silk labels such pads are hard to find (`LAY-7`).

**How to check.** For each bus line (I2C from `NET-4`, UART/SPI/SWD by pin names), a test point or connector pin on the net. A connector counts by the rule of [`berc probe-access`](../../probe-access.md): not a USB, HDMI, RJ45, card, FPC or coaxial one, and not one with a pad pitch below `min_connector_pitch`, read from the board file or the footprint name. A connector of unknown pitch counts.

**Fix.** A test point per line plus a nearby ground; on SWD, also NRST (`DBG-17`).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."TEST-5"]`, or for one run with `--set TEST-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `TEST-5.min_connector_pitch` | 1.27 mm | the narrowest pad pitch of a connector that a probe or a soldered wire still goes to |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only TEST-5` reports on it.

### `test-5_bring_up_test_points`

<div class="berc-sheet" markdown>
![The test schematic test-5_bring_up_test_points](../../assets/schematics/test-5_bring_up_test_points.svg#only-light){ width="2738" }
![The test schematic test-5_bring_up_test_points](../../assets/schematics/test-5_bring_up_test_points-dark.svg#only-dark){ width="2738" }
</div>

```text
  suggestion TEST-5 #ydv    /SDA (I2C bus /I2C) has no test point or header pin
                            net /SDA
                            fix: a test point per line plus a nearby ground; on SWD also NRST
  suggestion TEST-5 #6sq    /SWCLK (SWD) has no test point or header pin
                            net /SWCLK
                            fix: a test point per line plus a nearby ground; on SWD also NRST
  suggestion TEST-5 #3cg    /UART_RX (UART) has no test point or header pin
                            net /UART_RX
                            fix: a test point per line plus a nearby ground; on SWD also NRST
```

<<<<<<< HEAD
TEST-5 also fires on the test schematics of other checks: `bkf-12_pull_ups_to_switched_rail`, `bkf-8_device_off_on_live_bus`, `bom-4_placement`, `boot-11_late_straps`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `conn-13_mirrored_mezzanine`, `conn-14_ffc_same_side`, `conn-19_high_voltage_next_to_logic`, `conn-8_micro_hdmi_pinout`, `dbg-11_uart_spi_resistors`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-15_builds`, `dbg-18_bus_access`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-5_silent_flags`, `err-1_errata_in_the_circuit`, `gnd-1_split_grounds`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `hs-13_source_side`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_split_pull_ups`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `lay-25_hot_neighbours`, `lib-2_standard_pinouts`, `lib-7_hidden_reset_function`, `logic-5_waiting_controllers`, `lvl-11_loaded_shifters`, `lvl-15_mosfet_on_fast_lines`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-9_gate_reference`, `mem-11_eeprom_write_protect`, `mem-4_flash_control_pins`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-4_uart_names`, `seq-9_switched_supplies`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-21_modem_lines`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `wire-1_single_pin_nets`.
=======
TEST-5 also fires on the test schematics of other checks: `bkf-12_pull_ups_to_switched_rail`, `bkf-8_device_off_on_live_bus`, `bom-4_placement`, `boot-11_late_straps`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `boot-9_loaded_straps`, `conn-13_mirrored_mezzanine`, `conn-14_ffc_same_side`, `conn-19_high_voltage_next_to_logic`, `conn-8_micro_hdmi_pinout`, `dbg-11_uart_spi_resistors`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-15_builds`, `dbg-18_bus_access`, `dbg-1_swd_not_connected`, `dbg-20_stuck_bus`, `dbg-5_silent_flags`, `err-1_errata_in_the_circuit`, `gnd-1_split_grounds`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `hs-13_source_side`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `lay-25_hot_neighbours`, `lib-2_standard_pinouts`, `lib-7_hidden_reset_function`, `logic-5_waiting_controllers`, `lvl-11_loaded_shifters`, `lvl-15_mosfet_on_fast_lines`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-9_gate_reference`, `mem-11_eeprom_write_protect`, `mem-4_flash_control_pins`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-4_uart_names`, `seq-9_switched_supplies`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-21_modem_lines`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `short-5_fixture_short`, `wire-1_single_pin_nets`.
>>>>>>> 39a352cf

<!-- berc:generated-end -->

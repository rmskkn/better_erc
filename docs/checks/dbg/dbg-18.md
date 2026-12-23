# `DBG-18` I2C or SPI buses not reachable at a header or test points for a bus analyser

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on `NET-4` |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** Buses (`NET-4` for I2C, SPI by pin names), test points, connectors with their kind and pad pitch.

**What it catches.** I2C (SCL, SDA) and SPI (SCK, MOSI, MISO, CS) buses whose lines cannot be reached by a logic analyser clip: no test points, no header, only fine-pitch pins.

**Why it matters.** Most "sensor not found" and "reads garbage" bugs end with a logic analyser on the bus. On a board with QFN and 0402 parts there is nowhere to clip; the probe wires get soldered to a pull-up resistor, which works once and lifts a pad the second time.

**Example.** An IMU on SPI next to a QFN MCU with its 0402 decoupling: the only reachable metal is the via under the chip select trace.

**How to check.** For each bus line, look for a test point or connector pin on the net; report buses with none (same data as `RPT-15`, `TEST-5`). A connector counts by the rule of [`berc probe-access`](../../probe-access.md): not a USB, HDMI, RJ45, card, FPC or coaxial one, and not one with a pad pitch below `min_connector_pitch`, read from the board file or the footprint name. A connector of unknown pitch counts.

**Fix.** A test point per line plus GND, or an unpopulated 2.54 mm header (a footprint costs nothing).

**References.** XJTAG DFT (bring control and observation signals to a connector); catalogue `TEST-5`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."DBG-18"]`, or for one run with `--set DBG-18.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `DBG-18.min_connector_pitch` | 1.27 mm | the narrowest pad pitch of a connector that a probe or a soldered wire still goes to |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-18` reports on it.

### `dbg-18_bus_access`

<div class="berc-sheet" markdown>
![The test schematic dbg-18_bus_access](../../assets/schematics/dbg-18_bus_access.svg#only-light){ width="2724" }
![The test schematic dbg-18_bus_access](../../assets/schematics/dbg-18_bus_access-dark.svg#only-dark){ width="2724" }
</div>

```text
  suggestion DBG-18 #kcc    SPI bus /IMU_SCK: /IMU_SCK, /IMU_MOSI, /IMU_MISO and /IMU_CS reach no test point or header for an analyser
                            net /IMU_CS, net /IMU_MISO, net /IMU_MOSI, net /IMU_SCK
                            fix: a test point per line plus GND, or an unpopulated 2.54 mm header
  suggestion DBG-18 #sqc    I2C bus /I2C: /SDA reaches no test point or header for an analyser
                            net /SDA
                            fix: a test point per line plus GND, or an unpopulated 2.54 mm header
```

DBG-18 also fires on the test schematics of other checks: `bkf-12_pull_ups_to_switched_rail`, `bkf-8_device_off_on_live_bus`, `boot-3_wrong_boot_level`, `boot-7_flash_on_second_select`, `boot-8_waiting_hubs`, `conn-13_mirrored_mezzanine`, `conn-14_ffc_same_side`, `conn-8_micro_hdmi_pinout`, `dbg-11_uart_spi_resistors`, `dbg-15_builds`, `dbg-20_stuck_bus`, `dbg-5_silent_flags`, `dbg-9_switch_bypass`, `err-1_errata_in_the_circuit`, `gnd-1_regulator_grounds`, `gnd-1_split_grounds`, `gnd-4_net_across_barrier`, `gnd-5_parts_across_barrier`, `hs-13_source_side`, `i2c-10_non_equal_pull_ups`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-12_smbus_devices`, `i2c-13_static_offset_buffers`, `i2c-14_push_pull_translator`, `i2c-15_switch_channels`, `i2c-16_reserved_address`, `i2c-17_address_straps`, `i2c-18_discrete_translator`, `i2c-18_isolated_segment`, `i2c-19_segment_pull_ups_off`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-1_split_pull_ups`, `i2c-20_clock_stretching`, `i2c-21_bus_capacitance`, `i2c-22_several_masters`, `i2c-2_multiple_pull_ups`, `i2c-4_gpio_pull_ups`, `i2c-4_pull_up_to_signal`, `i2c-4_strap_gated_bus`, `i2c-5_address_collision`, `i2c-5_same_address_on_linked_board`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `i2c-8_weak_pull_ups`, `i2c-9_non_standard_pull_ups`, `lay-25_hot_neighbours`, `lib-2_standard_pinouts`, `lvl-11_loaded_shifters`, `lvl-15_mosfet_on_fast_lines`, `lvl-3_dead_weight_translators`, `lvl-4_translator_pull_ups`, `lvl-5_one_way_signals`, `lvl-9_gate_reference`, `mem-11_eeprom_write_protect`, `mem-4_flash_control_pins`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-5_debug_pins_reused`, `seq-9_switched_supplies`, `ser-18_shared_chip_select`, `ser-19_chip_select_pull_up`, `ser-2_chip_select_grounded`, `ser-5_incomplete_buses`, `ser-6_device_left_out`, `short-5_fixture_short`, `test-5_bring_up_test_points`.

<!-- berc:generated-end -->

# `DBG-11` Suggest 0R on USART TX, RX, CTS, RTS and SPI MOSI, MISO, as they're often wrong

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist (`NET-12` for pins named by port only |

**Data it needs:** graph, part classes.

<!-- berc:facts-end -->

**Looks at.** UART and SPI nets (pin names, `NET-12`), series resistors.

**What it catches.** UART (TX, RX, RTS, CTS) and SPI data lines (MOSI, MISO) between two parts, or to a connector, with no series resistor footprint.

**Why it matters.** These are the signals most often crossed wrong: TX to TX, RTS to RTS, MISO to MOSI, because "TX" can mean "this pin sends" or "the net to the other side's TX". A pair of 0 Ω footprints (or a crossover option) turns a respin into a rework. The resistor also isolates a module that back-powers through its RX (`BKF-1`) and is a probe point.

**Example.** The SBU lines of a USB-C port carry a UART in both plug orientations (SBU1 = TX or RX), so each line needs a path to both a TX and an RX pin of the MCU; an MCU-to-GPS link where both sides' TX pins meet on one net is the plain version of the same mistake.

**How to check.** Nets that join a UART or SPI data pin to another part or a connector without a resistor in the path; `MUX-1` and `NAME-4` catch the crossing itself.

**Fix.** 0 Ω in each line near the MCU, or a 2×2 footprint that allows straight and crossed fitting.

**References.** SparkFun, *Serial Communication* ("Rules and wiring": TX to RX) ([learn.sparkfun.com/tutorials/serial-communication](https://learn.sparkfun.com/tutorials/serial-communication/all)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only DBG-11` reports on it.

### `dbg-11_uart_spi_resistors`

<div class="berc-sheet" markdown>
![The test schematic dbg-11_uart_spi_resistors](../../assets/schematics/dbg-11_uart_spi_resistors.svg#only-light){ width="1957" }
![The test schematic dbg-11_uart_spi_resistors](../../assets/schematics/dbg-11_uart_spi_resistors-dark.svg#only-dark){ width="1957" }
</div>

```text
  suggestion DBG-11 #gcy    /GPS_TX: U1.3 (PA2/USART2_TX) and U2.2 (TXD) meet with no series resistor footprint
                            net /GPS_TX, pin U1.3, pin U2.2
                            fix: a 0 Ω in each line near the MCU, or a 2×2 footprint that allows straight and crossed fitting
  suggestion DBG-11 #tjz    /MISO: U1.6 (PA6/SPI1_MISO) and U3.2 (MISO) meet with no series resistor footprint
                            net /MISO, pin U1.6, pin U3.2
                            fix: a 0 Ω in each line near the MCU, or a 2×2 footprint that allows straight and crossed fitting
```

DBG-11 also fires on the test schematics of other checks: `boot-2_shared_straps`, `boot-9_loaded_straps`, `clk-19_crystal_tolerance`, `clk-1_usb_can_without_crystal`, `conn-1_bare_lines`, `conn-3_one_way_on_bus`, `conn-5_ground_per_pair`, `conn-9_two_way_on_logic`, `dbg-14_fine_pitch_console`, `dbg-14_uart_console`, `dbg-18_bus_access`, `dbg-5_silent_flags`, `drv-13_switched_ground`, `eth-11_series_resistors`, `eth-5_bob_smith`, `lib-2_standard_pinouts`, `lvl-11_loaded_shifters`, `lvl-12_direction_pins`, `lvl-14_channel_directions`, `lvl-5_one_way_signals`, `mux-1_swapped_signals`, `mux-2_pin_lacks_function`, `mux-4_reset_pin_as_gpio`, `mux-7_signal_on_two_pins`, `name-4_uart_names`, `pas-15_capacitors_that_reverse`, `pas-36_choke_for_a_slow_bus`, `rf-1_tuning_network`, `ser-17_logic_supply`, `ser-1_uart_not_crossed`, `ser-21_modem_lines`, `ser-23_bus_ground`, `ser-5_incomplete_buses`, `ser-7_can_lines_crossed`, `ser-8_flow_control_not_crossed`, `test-3_harness_pins`, `test-5_bring_up_test_points`, `wire-1_single_pin_nets`.

<!-- berc:generated-end -->

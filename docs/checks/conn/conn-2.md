# `CONN-2` GPIOs straight to connectors without series protection

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | easy, depends on netlist |

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** Connector pins, IC pins on the same net, series resistors.

**What it catches.** An MCU or logic pin on the same net as a connector pin with no series resistor between them (protection diodes alone do not count); on long or off-board lines a series resistor of about 1 kΩ, or a buffer, is the usual minimum.

**Why it matters.** A TVS clamps fast transients, but it clamps at its breakdown voltage, above the pin's supply: a sustained overvoltage (a short to a neighbouring 12 V pin, a miswired cable, the other board powered first) then drives current straight into the pin's own clamp diodes. MCUs allow only a few milliamps of injected current: the STM32G0B1 allows −5 mA per pin, no positive injection at all on its FT pins and 25 mA summed over the chip (DS13560 Table 22). A series resistor turns a volt of overdrive into a small, legal current and also slows the edges that leave the board.

**Example.** The USB-C plug contacts A2 and B2 (TX1+, TX2+) go straight to two GPIOs of an STM32G0B1 with an ESD array only, no series resistor and no overvoltage protection. A damaged cable or a bit of debris that bridges them to VBUS (up to 20 V once PD has negotiated) puts that voltage on the MCU pin with only the ESD array to stop it. A line with 255 Ω in series, a 5V6 Zener on the MCU side and a 12 V TVS at the connector is the safe form: a 12 V fault there drives about 25 mA into the Zener, not into the MCU.

**How to check.** Pins of ICs (MCU, logic, transceiver logic side) on a net that also has a connector pin, with no resistor, ferrite or buffer between them (`find_chains`). Pins of interfaces that cannot take a series resistor (USB, Ethernet, high-speed lanes) are exempt by net class.

**Fix.** 100 Ω-1 kΩ in series near the connector, behind the TVS; size it from the worst fault voltage and the pin's injection limit, and check it against the signal's speed and the receiver's input current. A buffer or a translator with Ioff for lines that need drive.

**References.** DS13560 Table 22 (IINJ(PIN), ∑IINJ(PIN)); SSZB130 §2.1; Ott §15.6 (hardening sensitive circuits).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-2` reports on it.

### `conn-2_gpio_protection`

<div class="berc-sheet" markdown>
![The test schematic conn-2_gpio_protection](../../assets/schematics/conn-2_gpio_protection.svg#only-light){ width="1790" }
![The test schematic conn-2_gpio_protection](../../assets/schematics/conn-2_gpio_protection-dark.svg#only-dark){ width="1790" }
</div>

```text
  suggestion CONN-2 #1w7    /IO_A goes straight from J1.2 (Pin_2) to U1.3 (PA0) with nothing in series: a fault on the cable drives the pin's clamp diodes
                            net /IO_A, pin J1.2, pin U1.3
                            fix: 100 Ω-1 kΩ in series near the connector, behind the TVS, sized from the worst fault voltage and the pin's injection limit; a buffer with Ioff for lines that need drive
  suggestion CONN-2 #h9v    /IO_C goes straight from J1.4 (Pin_4) to U1.5 (PA2) with nothing in series: a fault on the cable drives the pin's clamp diodes
                            net /IO_C, pin J1.4, pin U1.5
                            fix: 100 Ω-1 kΩ in series near the connector, behind the TVS, sized from the worst fault voltage and the pin's injection limit; a buffer with Ioff for lines that need drive
```

CONN-2 also fires on the test schematics of other checks: `bat-5_battery_polarity`, `bkf-11_vbus_on_rail`, `bkf-9_driven_while_off`, `boot-1_floating_boot_pin`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-6_blocked_bootloader`, `clk-14_push_pull_reset`, `clk-17_watchdog_wired_hard`, `conn-15_debug_pinouts`, `conn-16_floating_shell`, `conn-17_look_alike_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `conn-1_bare_lines`, `conn-5_ground_per_pair`, `conn-9_two_way_on_logic`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `dbg-14_fine_pitch_console`, `dbg-17_swd_without_reset`, `dbg-19_target_voltage`, `dbg-1_swd_not_connected`, `dbg-21_jtag_pulls`, `dbg-22_swd_pulls`, `dbg-2_swd_series_resistors`, `dbg-3_no_leds`, `dbg-6_unmeasured_rails`, `drv-15_no_dead_time`, `drv-19_gate_resistor`, `gnd-5_parts_across_barrier`, `hs-11_sideband`, `hs-13_source_side`, `hs-14_source_side`, `hs-3_buffered_clock`, `i2c-21_bus_capacitance`, `i2c-6_coarse_connectors`, `i2c-7_segments`, `io-17_pull_window`, `leak-6_pulls_in_sleep`, `lib-7_hidden_reset_function`, `logic-6_pin_currents`, `logic-7_fan_tach`, `logic-7_mcu_switched_resistor`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-5_card_detect_switch`, `mem-7_uhs_on_fixed_supply`, `mux-1_swapped_signals`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `mux-7_signal_on_two_pins`, `mux-8_tolerant_pins`, `rate-19_pd_vbus_ratings`, `seq-3_card_supply`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `test-5_bring_up_test_points`, `usb-13_vbus_sense`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-7_two_terminations`, `wire-1_single_pin_nets`.

<!-- berc:generated-end -->

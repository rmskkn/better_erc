# `CLK-7` No capacitor on a reset_n input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-1 |

**Data it needs:** graph, part classes, rails. **Folds in:** [`CLK-6`](clk-6.md).

<!-- berc:facts-end -->

**Looks at.** Reset pins.

**What it catches.** An active-low reset input with no capacitor to ground.

**Why it matters.** The capacitor filters noise and ESD on a high-impedance node and, with the pull-up, holds the part in reset until the supply is up. Espressif recommends R = 10 kΩ and C = 1 µF on CHIP_PU for the power-up timing (ESP32 checklist). On STM32G0 the internal reset holder pulls NRST low until the capacitor is discharged (AN5096 §6.1.2), so a capacitor there is expected.

**Example.** An RP2350's `RUN` has 10 kΩ and 100 nF, and the pin also goes to the SWD header: without the capacitor, that header and whatever cable hangs on it feed noise straight into the reset.

**How to check.** Reset-role pins (`IMP-1`) whose net has no capacitor to ground.

**Fix.** 10-100 nF (1 µF where a power-up delay is wanted), within the driver's capability to pull it low.

**References.** ESP32 checklist; AN5096 §1.3.2, §6.1.2; Wikipedia, Power-on reset.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CLK-7` reports on it.

### `clk-7_reset_capacitors`

<div class="berc-sheet" markdown>
![The test schematic clk-7_reset_capacitors](../../assets/schematics/clk-7_reset_capacitors.svg#only-light){ width="2966" }
![The test schematic clk-7_reset_capacitors](../../assets/schematics/clk-7_reset_capacitors-dark.svg#only-dark){ width="2966" }
</div>

```text
  warning    CLK-7 #3ws     U1.3 (NRST) on /NRST: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered
                            net /NRST, pin U1.3
                            fix: 10-100 nF to ground (1 µF where a power-up delay is wanted), within what the drivers can pull low
  warning    CLK-7 #f5s     U2.3 (~{RST}) on /PHY_RST: an active-low reset with no capacitor to ground; noise, ESD and slow supply ramps reach it unfiltered
                            net /PHY_RST, pin U2.3
                            fix: 10-100 nF to ground (1 µF where a power-up delay is wanted), within what the drivers can pull low
```

CLK-7 also fires on the test schematics of other checks: `bkf-9_driven_while_off`, `boot-1_floating_boot_pin`, `boot-2_shared_straps`, `boot-3_wrong_boot_level`, `boot-4_ignored_boot_pin`, `boot-5_no_bootloader_entry`, `boot-6_blocked_bootloader`, `boot-9_loaded_straps`, `clk-17_watchdog_wired_hard`, `clk-5_internal_pull`, `clk-6_reset_buttons`, `conn-15_debug_pinouts`, `conn-18_supply_next_to_ground`, `conn-19_high_voltage_next_to_logic`, `dbg-17_swd_without_reset`, `dbg-19_target_voltage`, `dbg-20_stuck_bus`, `dbg-22_swd_pulls`, `err-1_errata_in_the_circuit`, `eth-12_reset_before_clock`, `i2c-10_non_equal_pull_ups`, `i2c-1_no_pull_ups`, `i2c-1_pull_ups_on_linked_board`, `i2c-2_multiple_pull_ups`, `i2c-5_same_address_on_linked_board`, `i2c-7_segments`, `i2c-9_non_standard_pull_ups`, `io-13_pulled_into_reset`, `io-18_button_debounce`, `leak-3_spare_pins`, `lib-7_hidden_reset_function`, `logic-2_two_controllers`, `logic-5_waiting_controllers`, `mem-10_ddr_reset_cke`, `mem-4_flash_control_pins`, `mem-6_emmc_supply_and_reset`, `mux-4_reset_pin_as_gpio`, `mux-5_debug_pins_reused`, `name-1_inverted_signal_styles`, `pas-27_array_neighbours`, `pas-41_wasted_precision`, `ser-21_modem_lines`, `ser-5_incomplete_buses`, `short-5_fixture_short`, `test-6_bring_up_nets`, `wire-2_similar_names`.

<!-- berc:generated-end -->

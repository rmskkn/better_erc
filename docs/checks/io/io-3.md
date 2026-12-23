# `IO-3` Enable driven by an MCU or SoC GPIO without a pull

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-9 |

**Data it needs:** graph, part classes, rails, values, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Enable and shutdown pins by their names, the pins and pulls on their nets, also behind one series part, and what the driving pins do in reset.

**What it catches.** An enable or shutdown pin of a regulator, load switch, driver or other part that only a port of an MCU, SoC, FPGA or I/O expander drives, or a tri-state output that can be off, with no pull on the net. The finding names the pins that drive it, when they do not, and the rail that may come up. A port that holds the off level from reset is fine, by the part data or by the `default_gpio_state` property of the driving part.

**Why it matters.** Enables decide whether rails, outputs and motors are on. Undefined during boot means a rail may come up when it should not, a load switch connects VBUS to a port before the firmware has negotiated anything, or a regulator glitches on every reset. Reboots happen more often than power-ups: watchdog, debugger reset, firmware update.

**Example.** A load switch feeds VBUS to a port, and only an MCU pin drives its EN. While the MCU is in reset, EN floats and the port may get power. With 10 kΩ from EN to ground, a halted MCU means VBUS off.

**How to check.** For each net with an enable or shutdown pin, collect what can set its level. A pull in either direction, an internal pull from the part data, a rail, or an output that always drives is enough. Where a transistor, diode, switch or connector is on the net, the check stays quiet. The property `default_gpio_state` on the driving part states the level of its pins in reset: `low`, `high`, `pull_down`, `pull_up`, `high_z` or `analog`. Output enables belong to `IO-12`, MOSFET gates to `IO-11`, CAN transceivers to `SER-15`, and regulator enables with nothing on them to `RAIL-24`. The enable of an oscillator usually has an internal pull, so it is reported only if the part data forbids leaving it open.

**Fix.** A pull to the off level.

**References.** SCBA004E §5; RP2350 §9.3 (GPIOs pulled low at reset); AN4899 §6.1.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only IO-3` reports on it.

### `io-3_enable_pulls`

<div class="berc-sheet" markdown>
![The test schematic io-3_enable_pulls](../../assets/schematics/io-3_enable_pulls.svg#only-light){ width="2575" }
![The test schematic io-3_enable_pulls](../../assets/schematics/io-3_enable_pulls-dark.svg#only-dark){ width="2575" }
</div>

```text
  error      IO-3 #m3m      U2.3 (EN) on /EN_NO_PULL: only U1.3 (PA0) drives it and nothing pulls it, so its level is undefined from power-up and through every reset of U1 until its firmware sets the pin: /OUT2 may turn on
                            net /EN_NO_PULL, pin U2.3
                            related: net /OUT2, pin U1.3
                            U2.3 = enable, on when high (derived pin name `EN` on a load switch)
                            fix: a pull resistor to the off level; if the driver holds that level in reset, state it in its `default_gpio_state` property
  error      IO-3 #9r8      U7.3 (~{EN}) on /EN_ON_IN_RESET: U5.3 (GPIO1) holds it low, the on level, from power-up and through every reset of U5 until its firmware sets the pin: /OUT7 may be on before firmware decides
                            net /EN_ON_IN_RESET, pin U7.3
                            related: net /OUT7, pin U5.3
                            U7.3 = enable, on when low (derived pin name `~{EN}` on a load switch)
                            driver in reset = low (partdb builtin:raspberrypi/rp2350.toml RP2350)
                            fix: a pull resistor to the off level; if the driver holds that level in reset, state it in its `default_gpio_state` property
  error      IO-3 #2c7      U3.3 (EN) on /EN_SERIES: only U1.5 (PA2) drives it and nothing pulls it, so its level is undefined from power-up and through every reset of U1 until its firmware sets the pin: /OUT3 may turn on
                            net /EN_SERIES, pin U3.3
                            related: net /OUT3, pin U1.5
                            U3.3 = enable, on when high (derived pin name `EN` on a load switch)
                            fix: a pull resistor to the off level; if the driver holds that level in reset, state it in its `default_gpio_state` property
```

IO-3 also fires on the test schematics of other checks: `bat-3_load_on_battery`, `bat-6_low_lockout`, `bkf-12_pull_ups_to_switched_rail`, `bkf-1_switched_domain`, `bkf-2_lines_across_domains`, `bkf-3_translator_body_diodes`, `bkf-7_fed_through_signals`, `bkf-8_device_off_on_live_bus`, `bkf-9_driven_while_off`, `dbg-15_builds`, `dbg-20_stuck_bus`, `dbg-7_enable_pulls`, `i2c-11_device_off_on_live_bus`, `i2c-11_sensors_on_second_sheet`, `i2c-19_segment_pull_ups_off`, `i2c-5_address_collision`, `io-9_bootloader_outputs`, `leak-2_pins_into_other_domains`, `pas-15_capacitors_that_reverse`, `pin-16_sagging_inputs`, `rail-13_disabled_boost`, `rail-15_enable_levels`, `rail-24_open_enables`, `seq-7_supply_order`, `test-4_forty_rails`.

<!-- berc:generated-end -->

# `CONN-1` No protection on lines going to connectors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, NET-2 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The signal contacts of connectors that take a cable, card or plug from outside, the resistors, ferrites and windings behind them, the protection parts on those nets, and the IC pins they reach.

**What it catches.** A net that leaves the board through a connector pin with no protection part on it: no TVS, no ESD array, no clamp diode pair, no series element that limits a fault.

**Why it matters.** A connector is where the outside world touches the board: a charged person or cable (IEC 61000-4-2: 8 kV contact discharge at the top level), a cable plugged in live, a wrong cable, a short to a neighbouring supply. On-chip ESD structures are rated for handling during assembly (a few hundred volts to 2 kV HBM), not for a system-level strike; the strike either kills the pin outright or weakens it so it leaks and fails months later. The board passes every bench test and fails in the field.

**Example.** An STM32 UART on a 4-pin JST to an external GPS module, TX and RX wired straight from the MCU to the connector: the first touch of the cable end by a user in a dry office takes out the RX pin. A protected line has a 12 V TVS and a spark gap at the connector, a 255 Ω series resistor and a 5V6 Zener behind it; that is what the check looks for.

**How to check.** Take the connectors whose kind says that they are reached from outside: USB, HDMI, RJ45, barrel jacks, terminal blocks and card sockets. Pin headers, flat cables, coaxial connectors and debug connectors may be internal and do not count, unless the project file gives them a `cable_length` or `hot_plug = true` under `[connectors.REF]`. `cable_length = 0` marks a connector as internal. From each contact on a signal, follow resistors, ferrites and windings up to 1 kΩ in all (`series_min`). The line is protected if a TVS, ESD array or Zener, another diode to a rail, to ground or to a clamped net, a varistor to ground, a Type-C port protector or an IC described as having ESD protection is on the way. Each connector with other lines that reach an IC pin gives one finding. The bus pins of CAN, LIN, RS-485 and RS-232 transceivers are left out because they are made for a cable, and so is a jack with built-in transformers. Lines that reach only a transistor or another connector are not reported, and a line is not followed through a diode in series. `series_min` is a chosen value.

**Fix.** A TVS or ESD array per line right at the connector, its ground short to the connector's ground or shield (SLVA680); working voltage above the signal's normal range, capacitance within what the interface allows (SSZB130 §3); a series resistor behind it for slow lines (`CONN-2`).

**References.** SSZB130 §1 (why external ESD protection), §2.1, §2.4 (IEC 61000-4-2 rating), §3 (devices per interface); SLVA680 §1, §2.1; Ott chapter 15 (§15.5 preventing ESD entry); IEC 61000-4-2.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."CONN-1"]`, or for one run with `--set CONN-1.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `CONN-1.series_min` | 1000 ohm | the series resistance between a contact and an IC that counts as protection without a clamp |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only CONN-1` reports on it.

### `conn-1_bare_lines`

<div class="berc-sheet" markdown>
![The test schematic conn-1_bare_lines](../../assets/schematics/conn-1_bare_lines.svg#only-light){ width="2628" }
![The test schematic conn-1_bare_lines](../../assets/schematics/conn-1_bare_lines-dark.svg#only-dark){ width="2628" }
</div>

```text
  warning    CONN-1 #2ba    /USB1_DM and /USB1_DP go from J1 to U1 with no TVS, ESD array or clamp diode: a discharge into the connector goes into the IC
                            part J1
                            related: net /USB1_DM, net /USB1_DP, part U1, pin J1.2, pin J1.3, pin U1.7, pin U1.8
                            fix: a TVS or ESD array on each line at the connector, with a low enough capacitance for the signal. If J1 is only reached inside the enclosure, set `cable_length = 0` under `[connectors.J1]` in the project file
                            input in1:cff4edbc7814019d
  warning    CONN-1 #xcr    /KEY goes from J2 to U1 with no TVS, ESD array or clamp diode: a discharge into the connector goes into the IC
                            part J2
                            related: net /KEY, part U1, pin J2.2, pin U1.3
                            fix: a TVS or ESD array on each line at the connector, with a low enough capacitance for the signal. If J2 is only reached inside the enclosure, set `cable_length = 0` under `[connectors.J2]` in the project file
                            input in1:3973390dc262dbd9
  warning    CONN-1 #trg    /STEER_IN goes from J8 to U4 with no TVS, ESD array or clamp diode: a discharge into the connector goes into the IC
                            part J8
                            related: net /STEER_IN, part U4, pin J8.1, pin U4.3
                            fix: a TVS or ESD array on each line at the connector, with a low enough capacitance for the signal. If J8 is only reached inside the enclosure, set `cable_length = 0` under `[connectors.J8]` in the project file
                            input in1:b7538efbd60fb5dc
```

CONN-1 also fires on the test schematics of other checks: `ana-18_cable_filters`, `ana-9_capacitive_loads`, `bkf-11_vbus_on_rail`, `conn-16_floating_shell`, `conn-18_supply_next_to_ground`, `conn-2_gpio_protection`, `conn-8_micro_hdmi_pinout`, `dbg-13_card_without_warning`, `dbg-13_watched_input`, `eth-8_pair_order`, `hs-10_pair_polarity`, `hs-12_lane_directions`, `hs-13_source_side`, `hs-1_coupling_capacitors`, `hs-3_buffered_clock`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `i2c-6_coarse_connectors`, `mem-12_card_power`, `mem-1_sd_pull_ups`, `mem-3_clk_and_detect_pulls`, `mem-5_card_detect_switch`, `mem-7_uhs_on_fixed_supply`, `name-3_unnamed_voltage`, `name-8_moving_rails`, `pas-19_resistor_ahead_of_clamp`, `rate-19_pd_vbus_ratings`, `seq-3_card_supply`, `ser-1_uart_not_crossed`, `ser-20_rs232_into_mcu`, `ser-4_lvds_termination`, `short-12_pair_halves_tied`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-12_battery_devices`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-17_id_pin`, `usb-1_no_rd`, `usb-20_dead_battery`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-4_shield`, `usb-7_two_terminations`.

<!-- berc:generated-end -->

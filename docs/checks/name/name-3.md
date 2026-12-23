# `NAME-3` Power net names without voltage when it's clearly fixed

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on `NET-5` (sources, missing today), MPN decoding for fixed regulators |

**Data it needs:** graph, part classes, values, rails, pin roles.

<!-- berc:facts-end -->

**Looks at.** The names of the rails with one known voltage: the outputs of fixed regulators, the outputs that a feedback divider and a known reference set, and VBUS of a USB device port that gets 5 V only (USB-B, micro USB, or Type-C with only a 5.1 kΩ Rd on each CC contact).

**What it catches.** A rail with a fixed voltage, known from its source, whose name says nothing about it: `VCC`, `VDD_MCU`, `PWR`, `VBUS` on a USB 2.0 device or a Type-C sink that only presents Rd (5 V only).

**What it leaves out.** A net the project file gives a voltage, a name whose digits spell the voltage (`VDD33`), nets that nobody named, rails behind a ferrite or a load switch, and a Type-C port with an IC or a pull-up on its CC lines, which may negotiate another voltage.

**Why it matters.** better_erc's power structure reads voltages from names (`+3V3`); a rail named `VCC` gets no voltage, so every check that compares levels skips it. Reviewers have to trace the regulator to know what a pin gets. `RAIL-3` and `RAIL-4` then catch names that state the wrong voltage, which only works if names state one.

**Example.** An AP2112K-3.3 output named `VDD_MCU`: the MCU's VDD pins sit on a net with no known voltage, so a 1.8 V-only sensor on the same rail is not flagged.

**How to check.** For each rail with a source whose output is fixed (a fixed-output regulator by MPN, a feedback divider with known reference, USB VBUS of a non-PD port), check whether the name carries the voltage.

The default of `digits_tolerance` (5 %) is a chosen value, not taken from a standard.

**Fix.** Put the voltage in the name in the project's style (`+3V3`, `+3V3_MCU`, `VBUS_5V0`).

**References.** better_erc `erc_analysis/src/power.rs` (voltage parsed from the name); catalogue `RAIL-2`, `RAIL-3`, `RAIL-4`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."NAME-3"]`, or for one run with `--set NAME-3.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `NAME-3.digits_tolerance` | 0.05 | how far digits in a name (`VDD33`) may be from the voltage and still state it, as a fraction of it |
| `NAME-3.rd` | 5100 ohm | the sink termination Rd of a Type-C port without power delivery |
| `NAME-3.rd_tolerance` | 0.2 | how far a CC pull-down may be from `rd` and still be an Rd, as a fraction |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-3` reports on it.

### `name-3_unnamed_voltage`

<div class="berc-sheet" markdown>
![The test schematic name-3_unnamed_voltage](../../assets/schematics/name-3_unnamed_voltage.svg#only-light){ width="2111" }
![The test schematic name-3_unnamed_voltage](../../assets/schematics/name-3_unnamed_voltage-dark.svg#only-dark){ width="2111" }
</div>

```text
  suggestion NAME-3 #kmd    VBUS is always 5 V (J2 is a USB port without power delivery), but its name does not say so
                            net VBUS, part J2
                            VBUS voltage = 5 V (derived VBUS without a power delivery controller)
                            fix: the voltage in the name, as in `+3V3_MCU` or `VBUS_5V0`
  suggestion NAME-3 #7w9    VCORE is always 1.2 V (U3 makes it), but its name does not say so
                            net VCORE, part U3
                            VCORE voltage = 1.2 V (derived the reference of U3 (partdb builtin:richtek/rt5760.toml RT5760) through its divider R1, R2)
                            fix: the voltage in the name, as in `+3V3_MCU` or `VBUS_5V0`
  suggestion NAME-3 #d3y    VDD_MCU is always 3.3 V (U1 makes it), but its name does not say so
                            net VDD_MCU, part U1
                            VDD_MCU voltage = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            fix: the voltage in the name, as in `+3V3_MCU` or `VBUS_5V0`
```

NAME-3 also fires on the test schematics of other checks: `bkf-11_terminal_block`, `bkf-11_vbus_on_rail`, `conn-1_bare_lines`, `conn-2_gpio_protection`, `hs-10_pair_polarity`, `hs-4_pair_asymmetry`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `mem-12_card_power`, `rail-11_feedback_sense_point`, `rail-12_usb_ports`, `rail-15_enable_levels`, `rail-25_usb_ports`, `rail-9_usb_ports`, `rate-19_pd_vbus_ratings`, `seq-4_soft_start`, `seq-6_hard_turn_on`, `short-12_pair_halves_tied`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-12_battery_devices`, `usb-13_vbus_sense`, `usb-14_hub_straps`, `usb-15_one_lane`, `usb-16_vbus_gnd_pins`, `usb-17_id_pin`, `usb-18_cc_protection`, `usb-19_receptacle_variant`, `usb-1_no_rd`, `usb-2_side_contacts`, `usb-3_sbu_pull_downs`, `usb-4_shield`, `usb-5_device_bulk`, `usb-6_host_bulk`, `usb-7_two_terminations`, `usb-8_cc_role`, `usb-9_cc_tied`.

<!-- berc:generated-end -->

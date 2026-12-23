# `NAME-8` Fixed-voltage name on a net that is not fixed

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-5`, `CFG-2` |

**Missing:** regulators set over I2C; an external supply without a range in the project file.

**Data it needs:** graph, part classes, values, rails, rail voltages, pin roles, signal following. **Folds in:** [`RAIL-3`](../rail/rail-3.md).

<!-- berc:facts-end -->

**Looks at.** Rails with a voltage in their name, and what feeds them: a range in the project file, the VBUS of a Type-C port, batteries, and the feedback dividers of regulators (`NET-5`, `CFG-2`).

**What it catches.** A net named with a fixed voltage (`+5V`) whose source is not fixed: USB VBUS behind a PD sink, a battery, an adjustable regulator, an external supply.

**Why it matters.** Everyone downstream trusts the name: parts get rated for 5 V, a header pin is labelled 5 V, a user plugs a 5 V-only device into it. With PD the port can negotiate up to 20 V. better_erc's checks also take the name's voltage as fact.

**Example.** A header pin is named and silkscreened `+5V`, but it is the VBUS of a USB-C receptacle behind a switch: 5 V by default, up to 20 V after PD. A name such as `VBUS_SW`, on the net and the silkscreen, promises no voltage.

**How to check.** A rail whose name states a voltage is reported when one of these feeds it:

- a net that the project file gives a range (`voltage = { min = 9, max = 36 }`), where an end of the range is further from the name's voltage than `voltage_tolerance`. Ferrites, fuses, filter inductors and load switches pass the range on;
- the VBUS of a Type-C connector with a Power Delivery controller on CC, directly or behind a fuse, diode, transistor or load switch. The controller is a UCPD peripheral of an MCU, or a part whose description names Power Delivery. If on-board power may also drive VBUS, only the nets joined to the contacts without a switch count;
- a battery terminal, unless the name says battery (`VBAT_3V7`);
- a regulator with a branch off its feedback divider that a transistor or an IC output drives, where the branch moves the output by more than `voltage_tolerance`.

A net that the project file gives one voltage counts as fixed. A regulator set over I2C, and a supply on a connector without a range in the project file, are not found.

The default of `voltage_tolerance` (10 %) is a chosen value, not taken from a standard.

**Fix.** Name the net by what it is (`VBUS_SW`, `VBAT`, `VIN`), and rate everything on it for the full range (`RATE-19`).

**References.** Catalogue `RAIL-3`, `RATE-19`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."NAME-8"]`, or for one run with `--set NAME-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `NAME-8.voltage_tolerance` | 0.1 | how far a rail may move from the voltage in its name, as a fraction of that voltage |
| `NAME-8.vbus_max` | 5.5 V | the highest VBUS of a port with no USB Power Delivery and no voltage in the project file |
| `NAME-8.pd_vbus_max` | 20 V | the highest VBUS taken for a port with a USB Power Delivery controller on CC, unless the project file states the net's voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only NAME-8` reports on it.

### `name-8_moving_rails`

<div class="berc-sheet" markdown>
![The test schematic name-8_moving_rails](../../assets/schematics/name-8_moving_rails.svg#only-light){ width="2571" }
![The test schematic name-8_moving_rails](../../assets/schematics/name-8_moving_rails-dark.svg#only-dark){ width="2571" }
</div>

```text
  warning    NAME-8 #waj    /+12V is named for 12 V and /+12V_F for 12 V, but the project file says /+12V moves between 9 V and 36 V
                            net /+12V, net /+12V_F
                            /+12V voltage by name = 12 V (derived voltage from the net name)
                            /+12V_F voltage by name = 12 V (derived voltage from the net name)
                            /+12V voltage = 9 V to 36 V (project name-8_moving_rails.berc.toml nets."/+12V".voltage)
                            fix: a name that says what the net is and no voltage (VBUS_SW, VBAT, VIN), on the net and the silkscreen, and parts rated for the full range
                            input in1:4be8e5cd686f8511
  warning    NAME-8 #c8x    /+1V2 is named for 1.2 V, but Q2 moves the feedback of U3, which raises the output by 50 % or more
                            net /+1V2, part U3
                            related: part Q2, part R6
                            /+1V2 voltage by name = 1.2 V (derived voltage from the net name)
                            output change = 50 % (derived NAME-8: a feedback branch pulled to ground, Rtop·Rbottom / (Rbranch·(Rtop + Rbottom)))
                            fix: a name that says what the net is and no voltage (VBUS_SW, VBAT, VIN), on the net and the silkscreen, and parts rated for the full range
                            input in1:0f1f91b32a36184a
  warning    NAME-8 #tdy    /+3V0_RTC is named for 3 V, but it is the terminal of the battery BT1, whose voltage falls as it empties
                            net /+3V0_RTC, part BT1
                            /+3V0_RTC voltage by name = 3 V (derived voltage from the net name)
                            fix: a name that says what the net is and no voltage (VBUS_SW, VBAT, VIN), on the net and the silkscreen, and parts rated for the full range
                            input in1:4f80841588ce73d4
  warning    NAME-8 #rry    /+5V_HDR is named for 5 V, but it is the VBUS of J1 behind Q1: U1 can negotiate up to 20 V (estimate)
                            net /+5V_HDR, part J1
                            related: part Q1, part U1
                            /+5V_HDR voltage by name = 5 V (derived voltage from the net name)
                            J1 VBUS = up to 20 V (assumed U1 can negotiate Power Delivery: VBUS up to `pd_vbus_max` unless the project file states less)
                            fix: a name that says what the net is and no voltage (VBUS_SW, VBAT, VIN), on the net and the silkscreen, and parts rated for the full range
                            input in1:155658f11b556f69
```

NAME-8 also fires on the test schematics of other checks: `pin-12_joined_sources`, `pin-8_tvs_standoff`.

<!-- berc:generated-end -->

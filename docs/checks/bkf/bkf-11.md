# `BKF-11` USB VBUS joined to a system rail

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** USB device ports (Type-B, Mini-B and Micro-B receptacles, Type-A plugs, Type-C connectors with Rd or a CC controller) and the supplies on the nets joined to their VBUS.

**What it catches.** A USB device port's VBUS tied straight to a rail that has another source (a regulator's output, a barrel jack, a battery, a second USB device port), with no diode, ideal diode or switch between them.

**Why it matters.** USB 2.0 forbids a device from sourcing current on VBUS at its upstream port at any time. A board that feeds its own 5 V into the host's VBUS fights the host's supply when both are on and back-powers the host port when the host is off; some hosts detect it and shut the port down, others are damaged. The D+ pull-up must also come from VBUS, so a self-powered device does not signal "attached" to a host that is off.

**Example.** A data logger powered from a 5 V barrel jack with the USB-C receptacle's VBUS tied to the same `+5V`: plugged into a laptop, both supplies drive VBUS; with the laptop asleep, the logger powers the laptop's port.

**How to check.** Take the nets joined to VBUS through fuses, ferrites, inductors, net ties and resistors up to 100 Ω. A diode, transistor, switch, load switch or jumper on the way ends the search. Another supply on those nets is a finding: a regulator's output, a barrel jack, a battery, a terminal block, or the VBUS of another device port. A terminal block counts when nothing on the board feeds its net and the net leads to a converter. A regulator that takes its input from the same nets is no supply. A port with its ID pin grounded or with a pull-up (Rp) on CC is a host and is left out. A Type-C port with a CC controller instead of resistors counts as a device port when its VBUS only feeds the board; one with nothing on CC is left out, because its role is not known. `connectors.REF.usb_role` in the project file settles the role. An On-The-Go port (stated there, or with its ID pin on an IC) supplies VBUS while it is a host, so a regulator on its VBUS that an output of the board switches is right. Pin headers are not counted: they may hand power out.

**Fix.** An ideal-diode or load switch between VBUS and the rail (or a power-path controller), VBUS sensing through a divider for "attached", and the D+ pull-up derived from VBUS.

**References.** USB 2.0 §7.2.1 "Classes of Devices" ("No device shall supply (source) current on VBUS at its upstream facing port at any time"), §7.1.5.1 (D+/D− pull-up powered from VBUS); SLVAE57 §5 "Reverse Polarity Protection vs Reverse Current Blocking".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BKF-11` reports on it.

### `bkf-11_terminal_block`

<div class="berc-sheet" markdown>
![The test schematic bkf-11_terminal_block](../../assets/schematics/bkf-11_terminal_block.svg#only-light){ width="2174" }
![The test schematic bkf-11_terminal_block](../../assets/schematics/bkf-11_terminal_block-dark.svg#only-dark){ width="2174" }
</div>

```text
  warning    BKF-11 #s86    VBUS of USB device port J1 (/VBUS) is joined to the supply from J2 with no diode or switch: the board feeds the host's VBUS
                            net /VBUS, part J1, part J2
                            fix: an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer
```

### `bkf-11_vbus_on_rail`

<div class="berc-sheet" markdown>
![The test schematic bkf-11_vbus_on_rail](../../assets/schematics/bkf-11_vbus_on_rail.svg#only-light){ width="1517" }
![The test schematic bkf-11_vbus_on_rail](../../assets/schematics/bkf-11_vbus_on_rail-dark.svg#only-dark){ width="1517" }
</div>

```text
  warning    BKF-11 #9k9    VBUS of USB device port J10 (/VBUS_10) is joined to the supply from J11 with no diode or switch: the board feeds the host's VBUS
                            net /VBUS_10, part J10, part J11
                            fix: an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer
  warning    BKF-11 #dv6e   VBUS of USB device port J1 (/VBUS_1) is joined to the supply from J2 with no diode or switch: the board feeds the host's VBUS
                            net /VBUS_1, part J1, part J2
                            fix: an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer
  warning    BKF-11 #vfk    VBUS of USB device port J3 (/VBUS_3) is joined to the supply from U3 with no diode or switch: the board feeds the host's VBUS
                            net /VBUS_3, part J3, part U3
                            fix: an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer
  warning    BKF-11 #5ft    VBUS of the USB device ports J4 and J5 is joined (/VBUS_4) with no diode or switch: with two plugged in, one host feeds the other
                            net /VBUS_4, part J4, part J5
                            fix: an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer
```

BKF-11 also fires on the test schematics of other checks: `hs-10_pair_polarity`, `hs-5_usb_series_resistors`, `hs-6_usb_pull_up`, `hs-7_usb_dp_dm_swapped`, `hs-8_line_capacitance`, `short-12_pair_halves_tied`, `usb-10_plug_rd`, `usb-11_one_orientation`, `usb-16_vbus_gnd_pins`, `usb-1_no_rd`, `usb-4_shield`, `usb-9_cc_tied`.

<!-- berc:generated-end -->

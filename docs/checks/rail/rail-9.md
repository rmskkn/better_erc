# `RAIL-9` LDO headroom below its dropout at load

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, CFG-2, RPT-5 |

**Data it needs:** graph, part classes, rail voltages, pin roles, part data.

<!-- berc:facts-end -->

**Looks at.** The lowest input voltage of each linear regulator, its output voltage, and the dropout in the [part data](../../part-database.md) at the load current. The lowest input is the low end of the range in the project file, of the computed output of the regulator in front, or the voltage in the name; behind a diode, its forward voltage is taken off. A VBUS net without a voltage counts as `usb_c_vbus_min` when only Type-C connectors feed it, and as `usb_vbus_min` otherwise.

**What it catches.** An LDO whose minimum input voltage minus its output is less than its dropout at the load current. A datasheet gives the dropout at one current, usually the rated one, and the finding names it. When the project file states a smaller `current` for the output net, the dropout is scaled down in proportion to it.

Without a stated current the regulator is taken as fully loaded, and the finding is an estimate. An input that falls to the output voltage or below it has no headroom at any load.

**What it leaves out.** A regulator without a `dropout` in its part data, an input whose voltage is not known, and negative regulators.

**Why it matters.** In dropout the LDO is a resistor: the output follows the input down, ripple passes straight through (PSRR collapses) and the "3.3 V" rail is 3.1 V on a half-empty battery. It works on the bench supply and fails in the field.

**Example.** 3.3 V from a Li-ion cell through a TLV70233: dropout 260 mV typical, 375 mV maximum at 300 mA, so the rail falls out of regulation below about 3.7 V, which is most of the cell's discharge curve. A TLV70233 fed from a 3.32 V rail has no headroom at all and sits at about 3.2 V.

**How to check.** Take the lowest input from the source rail or the project file, the load current from `[nets."NAME"] current` of the output net, and the dropout from the datasheet at that current and temperature. A USB Type-C port supplies at least 4.75 V at its connector (`usb_c_vbus_min`). A port with an older connector may be low-power or on a bus-powered hub, which supply down to 4.40 V (`usb_vbus_min`). A USB connector of unknown kind counts as an older one, and so does a VBUS net on which no connector is found. The cable takes up to 125 mV more, which is not taken off.

**Fix.** A lower output voltage, a part with less dropout, a buck-boost, or a higher input rail.

**References.** SLVA079 §1 (dropout voltage); TLV702 §6.5 (VDO), §7.3.3, §7.4.2; TLV743P §8.1.2; Wikipedia, Low-dropout regulator; USB 2.0 §7.2.2 (voltage drop budget), table 7-7 (VBUS of a high-power and of a low-power port); USB Power Delivery R3.2 V1.1, table 7.25 (vSafe5V, 4.75 to 5.5 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-9"]`, or for one run with `--set RAIL-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-9.usb_vbus_min` | 4.4 V | the lowest VBUS of a USB port with a Type-A, Type-B, Mini or Micro connector, or one of unknown kind, for a VBUS net the project file gives no voltage |
| `RAIL-9.usb_c_vbus_min` | 4.75 V | the lowest VBUS of a USB Type-C port, for a VBUS net the project file gives no voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-9` reports on it.

### `rail-9_no_headroom`

<div class="berc-sheet" markdown>
![The test schematic rail-9_no_headroom](../../assets/schematics/rail-9_no_headroom.svg#only-light){ width="2092" }
![The test schematic rail-9_no_headroom](../../assets/schematics/rail-9_no_headroom-dark.svg#only-dark){ width="2092" }
</div>

```text
  error      RAIL-9 #bj9    U1 makes 3.3 V from VBAT, which goes down to 3 V: that leaves nothing for its dropout of 375 mV at 300 mA
                            net +3V3_A, net VBAT, part U1
                            VBAT lowest voltage = 3 V (project rail-9_no_headroom.berc.toml nets.VBAT.voltage)
                            +3V3_A voltage = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            U1 dropout at 300 mA = 375 mV (datasheet SLVSAG6D table 6.5 p. 5)
                            fix: a higher input rail, a regulator with less dropout, a lower output voltage, or a buck-boost
                            input in1:b2dca946f42452d2
  error      RAIL-9 #k0q    U2 makes 3.3 V from +3V5 at 3.5 V: that leaves 200 mV for its dropout of 375 mV at 300 mA (estimate)
                            net +3V3_B, net +3V5, part U2
                            +3V5 lowest voltage = 3.5 V (derived voltage from the net name)
                            +3V3_B voltage = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            U2 dropout at 300 mA = 375 mV (datasheet SLVSAG6D table 6.5 p. 5)
                            U2 load = 300 mA (assumed full load, no smaller current stated for +3V3_B)
                            fix: a higher input rail, a regulator with less dropout, a lower output voltage, or a buck-boost
                            input in1:e4a15c69020530f4
  error      RAIL-9 #k81    U3 makes 3.3 V from +3V9 through D1, which leaves 3.43 V: that leaves 130 mV for its dropout of 375 mV at 300 mA (estimate)
                            net +3V3_C, net VIN_C, part U3
                            related: net +3V9, part D1
                            +3V9 lowest voltage = 3.9 V (derived voltage from the net name)
                            D1 drop = 470 mV (assumed forward voltage at the current of CUS15S40 section 5 p. 2, 1.5 A, 25 °C)
                            +3V3_C voltage = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            U3 dropout at 300 mA = 375 mV (datasheet SLVSAG6D table 6.5 p. 5)
                            U3 load = 300 mA (assumed full load, no smaller current stated for +3V3_C)
                            fix: a higher input rail, a regulator with less dropout, a lower output voltage, or a buck-boost
                            input in1:64b9000f2489e085
```

### `rail-9_usb_ports`

<div class="berc-sheet" markdown>
![The test schematic rail-9_usb_ports](../../assets/schematics/rail-9_usb_ports.svg#only-light){ width="1047" }
![The test schematic rail-9_usb_ports](../../assets/schematics/rail-9_usb_ports-dark.svg#only-dark){ width="1047" }
</div>

```text
  error      RAIL-9 #taf    U2 makes 3.3 V from /VBUS_B, which goes down to 4.4 V: that leaves 1.1 V for its dropout of 1.2 V at 1 A (estimate)
                            net +3V3_B, net /VBUS_B, part U2
                            /VBUS_B lowest voltage = 4.4 V (assumed RAIL-9.usb_vbus_min)
                            +3V3_B voltage = 3.3 V (sch rail-9_usb_ports.kicad_sch)
                            U2 dropout at 1 A = 1.2 V (datasheet NCP1117-D p. 1, at 800 mA)
                            U2 load = 1 A (assumed full load, no smaller current stated for +3V3_B)
                            fix: a higher input rail, a regulator with less dropout, a lower output voltage, or a buck-boost
                            input in1:a47db7f7ae73844d
```

<!-- berc:generated-end -->

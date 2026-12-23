# `RAIL-25` Input range below the regulator's minimum Vin or UVLO

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-7, CFG-2 |

**Data it needs:** graph, part classes, rails, pin roles, part data. **Folds in:** [`RATE-12`](../rate/rate-12.md).

<!-- berc:facts-end -->

**Looks at.** The lowest voltage at the input of each regulator, against the minimum of its recommended supply range (`vin`) in the [part data](../../part-database.md). The lowest input is the low end of the range in the project file, of the computed output of the regulator in front, or the voltage in the name. A VBUS net without a voltage counts as `usb_c_vbus_min` when only Type-C connectors feed it, and as `usb_vbus_min` otherwise.

**What it catches.** A regulator whose input, at the low end of its range (a discharged battery, a sagging cable, the far end of a diode-OR), drops below the part's minimum operating Vin. Behind diodes the lowest of the rails in front counts, less the forward voltage of its diode, since that rail may be the only one with power.

**What it leaves out.** Load switches and chargers, a regulator without a `vin` minimum in its part data, an input whose voltage is not known, a diode without a `forward_voltage` in the part data, and an input that something besides diodes feeds. The UVLO threshold itself is not in the part data and is not compared.

**Why it matters.** Below UVLO the part turns off; around it, it may cycle on and off as the load pulls the input down and releases it. A 4.5 V-minimum buck on a 3-cell alkaline pack (3.0-4.8 V) runs only while the batteries are fresh.

**Example.** An AP64060 (4.5-40 V, UVLO 3.8 V falling) runs from VBUS through a 1N5819W diode-OR: the 4.75 V minimum of a Type-C VBUS minus a Schottky drop at load is near 4.3-4.4 V, below the 4.5 V the datasheet specifies though above UVLO, so the part keeps running out of its specified range on a weak port.

**How to check.** Compare the lowest voltage of the input rail, minus the series drops of diodes and switches on the way, with the part's minimum Vin, then with its UVLO threshold. A USB Type-C port supplies at least 4.75 V at its connector (`usb_c_vbus_min`). A port with an older connector may be low-power or on a bus-powered hub, which supply down to 4.40 V (`usb_vbus_min`). A USB connector of unknown kind counts as an older one, and so does a VBUS net on which no connector is found. The cable takes up to 125 mV more, which is not taken off.

**Fix.** A part with a lower minimum Vin, a buck-boost, an ideal diode instead of a Schottky in the OR, or an adjusted UVLO divider on EN where the source should be cut off (`PIN-16`).

**References.** AP64060 "Adjusting Undervoltage Lockout (UVLO)" and Electrical Characteristics; TLV702 §7.3.4; USB 2.0 §7.2.2 (voltage drop budget), table 7-7 (VBUS of a high-power and of a low-power port); USB Power Delivery R3.2 V1.1, table 7.25 (vSafe5V, 4.75 to 5.5 V).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-25"]`, or for one run with `--set RAIL-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-25.usb_vbus_min` | 4.4 V | the lowest VBUS of a USB port with a Type-A, Type-B, Mini or Micro connector, or one of unknown kind, for a VBUS net the project file gives no voltage |
| `RAIL-25.usb_c_vbus_min` | 4.75 V | the lowest VBUS of a USB Type-C port, for a VBUS net the project file gives no voltage |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-25` reports on it.

### `rail-25_low_input`

<div class="berc-sheet" markdown>
![The test schematic rail-25_low_input](../../assets/schematics/rail-25_low_input.svg#only-light){ width="2138" }
![The test schematic rail-25_low_input](../../assets/schematics/rail-25_low_input-dark.svg#only-dark){ width="2138" }
</div>

```text
  warning    RAIL-25 #crd   U1 needs at least 4.5 V at its input but runs from VBAT, which goes down to 3 V
                            net VBAT, part U1
                            VBAT lowest voltage = 3 V (project rail-25_low_input.berc.toml nets.VBAT.voltage)
                            U1 minimum input = 4.5 V (datasheet DS44123 p. 4)
                            fix: a regulator with a lower minimum input, a buck-boost, or less drop in front of it
                            input in1:0394806aaa186aea
  warning    RAIL-25 #f6e   U2 needs at least 4.5 V at its input but runs from VBUS through D1, which leaves 3.93 V (estimate)
                            net VIN_SYS, part U2
                            related: net VBUS, part D1
                            VBUS lowest voltage = 4.4 V (assumed RAIL-25.usb_vbus_min)
                            D1 drop = 470 mV (assumed forward voltage at the current of CUS15S40 section 5 p. 2, 1.5 A, 25 °C)
                            U2 minimum input = 4.5 V (datasheet DS44123 p. 4)
                            fix: a regulator with a lower minimum input, a buck-boost, or less drop in front of it
                            input in1:d3383104ff4d0068
```

### `rail-25_usb_ports`

<div class="berc-sheet" markdown>
![The test schematic rail-25_usb_ports](../../assets/schematics/rail-25_usb_ports.svg#only-light){ width="1910" }
![The test schematic rail-25_usb_ports](../../assets/schematics/rail-25_usb_ports-dark.svg#only-dark){ width="1910" }
</div>

```text
  warning    RAIL-25 #5kx   U3 needs at least 4.5 V at its input but runs from /VBUS_B, which goes down to 4.4 V (estimate)
                            net /VBUS_B, part U3
                            /VBUS_B lowest voltage = 4.4 V (assumed RAIL-25.usb_vbus_min)
                            U3 minimum input = 4.5 V (datasheet DS44123 p. 4)
                            fix: a regulator with a lower minimum input, a buck-boost, or less drop in front of it
                            input in1:f331d74ad45c85eb
```

<!-- berc:generated-end -->

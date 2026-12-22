# `USB-6` USB host port with less than 120 µF bulk on VBUS

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, CFG-2, IMP-6 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** USB Type-A receptacles and Type-C ports that supply VBUS and carry USB data, the switch or regulator that feeds them, and the capacitors to ground on VBUS.

**What it catches.** Host or hub downstream-facing ports that share one supply and have less than 120 µF on VBUS together, behind the power switch of a Type-A port or on either side of the switch of a Type-C port.

**Why it matters.** The 120 µF is the other half of the inrush budget of `USB-5`: when a device with its allowed 10 µF is attached, the charge comes from the host's bulk and the droop stays under 330 mV. With only a few µF the port voltage collapses on every attach, the devices already on that supply brown out, and the port switch may read the attach as a short and latch off.

**Example.** A carrier board whose downstream Type-A port is fed from the 5 V rail through a TPS2051-class switch with 10 µF after it: plugging in a USB stick with 10 µF dips VBUS by more than a volt, and the hub on the same rail drops its other devices.

**How to check.** A Type-A receptacle is a host port when a regulator, load switch, barrel jack or battery feeds its VBUS. A Type-C connector is one when on-board power reaches its VBUS, no resistor pulls CC to ground, and either a pull-up (Rp) sits on CC or a load switch only drives VBUS. A port without a wired D+ or D− is a power outlet and is left out. Add up the nominal values of the fitted capacitors to ground on VBUS and on the nets joined to it through fuses, ferrites, inductors, jumpers, net ties and resistors up to 100 Ω; for a Type-C port also those in front of its switch. Ports fed from the same net count as one group. Compare the sum with 120 µF. A group with a capacitor whose value does not read is left out. ESR and DC-bias derating are not judged.

**Fix.** 120 µF of low-ESR bulk (polymer, or ceramics with derating counted, `RPT-1`) close to the connectors. Type-C sources follow AN5225's values for the connector side, with the bulk behind the switch.

**References.** USB 2.0 §7.2.4.1 (CHPB no less than 120 µF per hub); AN5225 §14.3.2 (source mode capacitors).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-6"]`, or for one run with `--set USB-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-6.bulk_min` | 0.00012 F | the least capacitance on VBUS of the host ports that share one supply |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-6` reports on it.

### `usb-6_host_bulk`

<div class="berc-sheet" markdown>
![The test schematic usb-6_host_bulk](../../assets/schematics/usb-6_host_bulk.svg#only-light){ width="1627" }
![The test schematic usb-6_host_bulk](../../assets/schematics/usb-6_host_bulk-dark.svg#only-dark){ width="1627" }
</div>

```text
  warning    USB-6 #vzbk    USB host port J1 has only 10 µF (C1) on VBUS, less than 120 µF: a device's own 10 µF charges from it at attach and VBUS droops
                            net /VBUS_1, part J1
                            related: part C1
                            C1 = 10 µF (sch usb-6_host_bulk.kicad_sch)
                            bulk_min = 120 µF (derived USB-6 default)
                            fix: 120 µF or more of low-ESR bulk on VBUS close to the connectors; for a Type-C port, in front of its VBUS switch
  warning    USB-6 #q3n     USB host ports J2 and J3 share a supply and have only 57 µF (C2 and C3) on VBUS together, less than 120 µF: a device's own 10 µF charges from it at attach and VBUS droops
                            net /VBUS_2, net /VBUS_3, part J2, part J3
                            related: part C2, part C3
                            C2 = 47 µF (sch usb-6_host_bulk.kicad_sch)
                            C3 = 10 µF (sch usb-6_host_bulk.kicad_sch)
                            bulk_min = 120 µF (derived USB-6 default)
                            fix: 120 µF or more of low-ESR bulk on VBUS close to the connectors; for a Type-C port, in front of its VBUS switch
  warning    USB-6 #q6d     USB host port J7 has only 20 µF (C7 and C71) on VBUS, less than 120 µF: a device's own 10 µF charges from it at attach and VBUS droops
                            net /VBUS_7, part J7
                            related: part C7, part C71
                            C7 = 10 µF (sch usb-6_host_bulk.kicad_sch)
                            C71 = 10 µF (sch usb-6_host_bulk.kicad_sch)
                            bulk_min = 120 µF (derived USB-6 default)
                            fix: 120 µF or more of low-ESR bulk on VBUS close to the connectors; for a Type-C port, in front of its VBUS switch
```

<!-- berc:generated-end -->

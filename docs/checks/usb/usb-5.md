# `USB-5` USB device with more than 10 µF on VBUS

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-10, IMP-6 |

**Data it needs:** graph, part classes, values, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** Device ports (Type-B, Micro-B and Mini-B receptacles, Type-A plugs, Type-C with Rd or a CC controller that only sinks) and the capacitors to ground on VBUS, up to the first regulator, switch or series resistor of 1 Ω or more.

**What it catches.** A device (upstream-facing) port whose VBUS carries more than 10 µF, directly or behind ferrites, fuses, filter inductors and diodes, with no inrush limiter in front. The marked values may add up to 20 % more, the tolerance of the capacitors, so 10 µF with a few 100 nF beside it passes. Capacitors behind a regulator are not counted: whether it has a soft start is not known. A VBUS joined to a supply of the board is left to `BKF-11`.

**Why it matters.** USB 2.0 limits what a device may show at attach to 10 µF in parallel with 44 Ω, so the host's VBUS droops by no more than 330 mV and the other ports on the hub stay up. A larger capacitance charges from the host's bulk at attach: the host's port droops, other devices on the same hub reset or disconnect, and an over-current limit may trip. More bulk is allowed only behind a soft-start or a current limit.

**Example.** A USB dongle with more than 110 µF directly on its VBUS is plugged into a hub port: the port's VBUS droops and the hub resets. The same dongle droops a laptop's port in the same way. A 10 Ω resistor in series limits the inrush current; a load switch with soft start is the better fix.

**How to check.** Decide the port role (Rd on CC, a Type-B or Micro-B receptacle). Add up the capacitance on the VBUS net and on the nets reached through ferrites, 0 Ω ties and diodes, up to the first load switch or limiter, and compare with 10 µF. Look by hand at regulators that have no soft start: their output capacitors charge from VBUS too. A transistor passes when its body diode conducts from VBUS to the load, as with a P-MOSFET against reverse polarity: the capacitors behind it charge at attach whatever its gate does. Two transistors back to back, or one whose body diode blocks, count as a switch. `tolerance` (20 %) and `limiter_min` (1 Ω) are chosen values, not figures of a standard.

**Fix.** Keep ≤ 10 µF on VBUS and put the rest behind a load switch with controlled rise time (AN5225 suggests a gate-drain capacitor of 100 pF per 10 µF of load); or a dedicated inrush limiter.

**References.** USB 2.0 §7.2.4.1 (inrush current limiting: 10 µF ∥ 44 Ω, 330 mV droop); AN5225 §14.3.1 (sink mode: Cvbus 2.2 µF, bulk behind a switch), §14.3.4 (limit the inrush current in sink mode).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."USB-5"]`, or for one run with `--set USB-5.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `USB-5.capacitance_max` | 0.00001 F | the most capacitance a device may show on VBUS at attach |
| `USB-5.tolerance` | 0.2 | how far the marked values may add up to more than `capacitance_max`, as a fraction: the tolerance of the capacitors |
| `USB-5.limiter_min` | 1 ohm | the series resistance from which a resistor counts as an inrush limiter |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-5` reports on it.

### `usb-5_device_bulk`

<div class="berc-sheet" markdown>
![The test schematic usb-5_device_bulk](../../assets/schematics/usb-5_device_bulk.svg#only-light){ width="1627" }
![The test schematic usb-5_device_bulk](../../assets/schematics/usb-5_device_bulk-dark.svg#only-dark){ width="1627" }
</div>

```text
  warning    USB-5 #6ch     USB device port J1 has 57 µF on VBUS (C11 and C12) with no inrush limiter in front, more than 10 µF: the host's VBUS droops at attach, and other devices on its hub may reset
                            net /VBUS_1, part J1
                            related: part C11, part C12
                            C11 = 47 µF (sch usb-5_device_bulk.kicad_sch)
                            C12 = 10 µF (sch usb-5_device_bulk.kicad_sch)
                            capacitance_max = 10 µF (derived USB-5 default)
                            tolerance = 0.2 (derived USB-5 default)
                            fix: 10 µF or less on VBUS, the rest behind a load switch with a controlled rise time
  warning    USB-5 #tsz     USB device port J2 has 22 µF on VBUS (C21) with no inrush limiter in front, more than 10 µF: the host's VBUS droops at attach, and other devices on its hub may reset
                            net /VBUS_2, part J2
                            related: net /VIN_2, part C21
                            C21 = 22 µF (sch usb-5_device_bulk.kicad_sch)
                            capacitance_max = 10 µF (derived USB-5 default)
                            tolerance = 0.2 (derived USB-5 default)
                            fix: 10 µF or less on VBUS, the rest behind a load switch with a controlled rise time
  warning    USB-5 #ppj     USB device port J3 has 47 µF on VBUS (C31) with no inrush limiter in front, more than 10 µF: the host's VBUS droops at attach, and other devices on its hub may reset
                            net /VBUS_3, part J3
                            related: net /VIN_3, part C31
                            C31 = 47 µF (sch usb-5_device_bulk.kicad_sch)
                            capacitance_max = 10 µF (derived USB-5 default)
                            tolerance = 0.2 (derived USB-5 default)
                            fix: 10 µF or less on VBUS, the rest behind a load switch with a controlled rise time
  warning    USB-5 #d88n    USB device port J8 has 47 µF on VBUS (C81) with no inrush limiter in front, more than 10 µF: the host's VBUS droops at attach, and other devices on its hub may reset
                            net /VBUS_8, part J8
                            related: net /VIN_8, part C81
                            C81 = 47 µF (sch usb-5_device_bulk.kicad_sch)
                            capacitance_max = 10 µF (derived USB-5 default)
                            tolerance = 0.2 (derived USB-5 default)
                            fix: 10 µF or less on VBUS, the rest behind a load switch with a controlled rise time
```

<!-- berc:generated-end -->

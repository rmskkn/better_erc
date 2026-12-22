# `USB-19` Type-C receptacle variant without the pins the design needs

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, NET-7 |

**Data it needs:** graph, part classes, project file: connectors.usb_uses.

<!-- berc:facts-end -->

**Looks at.** The contacts on the symbol of each Type-C receptacle, and what the project file says the port carries (`connectors.REF.usb_uses`).

**What it catches.** A reduced Type-C receptacle (6-pin power-only, 12- or 16-pin USB 2.0) on a port that the project uses for more: SBU for an alternate mode or a sideband, TX/RX pairs for USB 3 or an alternate mode, D+/D− on a power-only part.

**Why it matters.** Reduced receptacles are popular because they are cheaper and easier to solder, but the missing contacts are simply not there: a signal routed to them in the schematic ends on a pin the footprint lacks or on a pad nothing mates with. It shows up only when the alternate mode or the SuperSpeed link never comes up.

**Example.** A power-only receptacle (GCT USB4125 class, VBUS, GND, CC1, CC2) chosen for a board that also needs USB 2.0 for firmware updates; or a 16-pin USB 2.0 receptacle (GCT USB4105 class) on a board that routes a DisplayPort alternate mode. A board that uses SBU for a sideband such as SWD can keep a 16-pin USB 2.0 receptacle, which still has those pins.

**How to check.** List the uses of the port in the project file: `usb2` needs D+ and D−, `usb3` the TX/RX pairs, `alternate_mode` the TX/RX pairs and SBU, `sideband` SBU. Each contact group a use needs must be on the symbol. The check is not run when no connector states `usb_uses`, and a receptacle without it is left out. A symbol pin that the footprint has no pad for is [LIB-16](../lib/lib-16.md)'s to find.

**Fix.** A receptacle variant with the needed contacts (24-pin full-featured for USB 3 or alternate modes).

**References.** Type-C Table 3-4 (full 24-pin assignment), Table 3-5 (USB 2.0-only support, unused contacts not connected); GCT, *USB4105 - USB 2.0 Connector Type C Horizontal Receptacle* [gct.co/connector/usb4105](https://gct.co/connector/usb4105) and *USB4125 - USB Charging Connector Type C Horizontal Receptacle* [gct.co/connector/usb4125](https://gct.co/connector/usb4125) (fetched through a headless browser); Wikipedia, USB-C "Receptacles".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-19` reports on it.

### `usb-19_receptacle_variant`

<div class="berc-sheet" markdown>
![The test schematic usb-19_receptacle_variant](../../assets/schematics/usb-19_receptacle_variant.svg#only-light){ width="2725" }
![The test schematic usb-19_receptacle_variant](../../assets/schematics/usb-19_receptacle_variant-dark.svg#only-dark){ width="2725" }
</div>

```text
  warning    USB-19 #2px    Type-C receptacle J1 has no D+ and D- for usb2, which the project file lists as its uses: the contacts are not there to wire
                            part J1
                            uses = usb2 (project usb-19_receptacle_variant.berc.toml connectors.J1.usb_uses)
                            fix: a receptacle with these contacts: 24 pins for SuperSpeed or an alternate mode, 16 pins for USB 2.0 and SBU
                            input in1:ed8613ffe44780e1
  warning    USB-19 #amr    Type-C receptacle J2 has no TX and RX pairs for usb3, which the project file lists as its uses: the contacts are not there to wire
                            part J2
                            uses = usb2, usb3 (project usb-19_receptacle_variant.berc.toml connectors.J2.usb_uses)
                            fix: a receptacle with these contacts: 24 pins for SuperSpeed or an alternate mode, 16 pins for USB 2.0 and SBU
                            input in1:b94d13ef1a912d0f
  warning    USB-19 #e0j    Type-C receptacle J3 has no TX and RX pairs for alternate_mode, which the project file lists as its uses: the contacts are not there to wire
                            part J3
                            uses = usb2, alternate_mode (project usb-19_receptacle_variant.berc.toml connectors.J3.usb_uses)
                            fix: a receptacle with these contacts: 24 pins for SuperSpeed or an alternate mode, 16 pins for USB 2.0 and SBU
                            input in1:9eb6701ac6ed2207
```

USB-19 also fires on the test schematics of other checks: `usb-3_sbu_pull_downs`.

<!-- berc:generated-end -->

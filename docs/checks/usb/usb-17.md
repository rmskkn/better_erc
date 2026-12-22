# `USB-17` Micro-B or Mini-B ID pin floating on an OTG port, or wired on a device-only port

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-2, NET-12 |

**Data it needs:** graph, part classes, rails, signal following.

<!-- berc:facts-end -->

**Looks at.** The ID pin of each Micro and Mini receptacle and what it reaches, and what the port is meant to be: the role in the project file (`connectors.REF.usb_role`), else an AB receptacle, else what the circuit does with VBUS.

**What it catches.** The ID pin left open on a port meant to be On-The-Go, or wired to an IC or to ground on a device-only port.

**Why it matters.** The ID pin is how an OTG controller learns which plug is in: a Micro-A plug ties ID to ground (< 10 Ω, become host), a Micro-B plug leaves it open or above 100 kΩ (stay device). If the receptacle's ID pin is not wired to the controller's ID input (with its pull-up), the board never becomes host with an OTG adapter. On a device-only port the pin has no function; wiring it to ground or to a GPIO only suggests a feature that is not there.

**Example.** An STM32F4 board with a Micro-AB receptacle and OTG_FS in the firmware plans, ID pin left unconnected: an OTG cable to a USB stick does nothing.

**How to check.** Take the role from `usb_role` (`device`, `host` or `otg`). Without it, a Micro-AB or Mini-AB receptacle and a port whose VBUS a load switch feeds count as On-The-Go, and a port whose VBUS only feeds a regulator or load switch counts as a device. The ID pin of an On-The-Go port must reach an IC; that of a device port must be open, apart from an ESD clamp. A host port, and a port that nothing describes, is left out. The MCU pin function (OTG_FS_ID) is not read.

**Fix.** OTG: ID to the controller's ID input with its pull-up, and a VBUS switch for host mode; device-only: leave it open and use a Micro-B receptacle.

**References.** Micro-USB §4.2, Table 4-2 (ID: Micro-A plug to GND, Micro-B open or > 100 kΩ, Ra_PLUG_ID 10 Ω, Rb_PLUG_ID 100 kΩ); AN4879 §3.3 (OTG applications through embedded PHY); Wikipedia, USB hardware "USB On-The-Go connectors".

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-17` reports on it.

### `usb-17_id_pin`

<div class="berc-sheet" markdown>
![The test schematic usb-17_id_pin](../../assets/schematics/usb-17_id_pin.svg#only-light){ width="3346" }
![The test schematic usb-17_id_pin](../../assets/schematics/usb-17_id_pin-dark.svg#only-dark){ width="3346" }
</div>

```text
  suggestion USB-17 #vta    USB On-The-Go port J1 (an AB receptacle takes the A plug of a host cable): J1.4 (ID) leads to no controller: an On-The-Go adapter goes unnoticed and the port never becomes a host
                            part J1, pin J1.4
                            fix: ID to the controller's ID input with its pull-up, and a switch that feeds VBUS as a host
  suggestion USB-17 #xs3    USB On-The-Go port J2 (U21 drives VBUS): J2.4 (ID) leads to no controller: an On-The-Go adapter goes unnoticed and the port never becomes a host
                            part J2, pin J2.4
                            related: net /VBUS_2, part U21
                            fix: ID to the controller's ID input with its pull-up, and a switch that feeds VBUS as a host
  suggestion USB-17 #vkx    USB On-The-Go port J3 (by the project file): J3.4 (ID) leads to no controller: an On-The-Go adapter goes unnoticed and the port never becomes a host
                            part J3, pin J3.4
                            USB role = On-The-Go (project usb-17_id_pin.berc.toml connectors.J3.usb_role)
                            fix: ID to the controller's ID input with its pull-up, and a switch that feeds VBUS as a host
  suggestion USB-17 #9r7    USB device port J4 (VBUS feeds U41): J4.4 (ID) goes to U4.5 (ID): the pin tells an On-The-Go port which plug is in, and does nothing here
                            part J4, pin J4.4
                            related: net /VBUS_4, part U41, pin U4.5
                            fix: ID open on a Micro-B or Mini-B receptacle; or state `usb_role` for the connector in the project file
  suggestion USB-17 #y7k    USB device port J5 (VBUS feeds U51): J5.4 (ID) goes to ground: the pin tells an On-The-Go port which plug is in, and does nothing here
                            part J5, pin J5.4
                            related: net /VBUS_5, part U51
                            fix: ID open on a Micro-B or Mini-B receptacle; or state `usb_role` for the connector in the project file
```

<!-- berc:generated-end -->

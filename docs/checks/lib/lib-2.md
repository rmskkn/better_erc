# `LIB-2` Connector pinout against its standard

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-2 |

**Missing:** HDMI type A, RS-232 on DE-9, RJ45.

**Data it needs:** graph, part classes, rails.

<!-- berc:facts-end -->

**Looks at.** The nets on the contacts of each connector with a known pinout: the one its `Internals` field or the project file states, or a built-in one that its symbol or footprint claims.

**What it catches.** A connector that follows a standard, or states what it mates with, whose nets do not land on the pins that pinout assigns.

**Why it matters.** Standard connectors mate with things the designer does not control: cables, programmers, other vendors' boards. A swapped pair or a ground on the wrong pin is invisible in the schematic, passes every connectivity check, and fails only when the first real cable is plugged in, sometimes by shorting a supply. Pinouts are also drawn from "looking into the connector" or "from the solder side" views, which mirrors them (`LIB-18`).

**Example.** A 4-pin JST SH connector drawn for a Qwiic cable, with the pin order taken from a view of the plug: SCL, SDA, 3.3 V, GND in place of GND, 3.3 V, SDA, SCL. The first sensor board plugged in gets its supply backwards through the I2C lines. The schematic passes ERC and every I2C check.

**How to check.** The pinout of a connector is, in this order:

1. The internals or pin roles stated for it ([part internals](../../part-internals.md)), such as `ftdi-uart-6`, `pmod-12` or a fan header.
2. `sata-data` for a connector with contacts 1 to 7 and SATA in its symbol or footprint name.
3. `displayport` for a connector with contacts 1 to 20 and DisplayPort in its symbol or footprint name, except Mini DisplayPort and embedded DisplayPort.
4. `qwiic` for a 4-pin JST SH connector that carries SDA, SCL, a supply and a ground.

A pin is wrong when it has a supply or a known interface signal where the pinout has ground, a ground or a known signal where it has a supply, a supply or ground where it has an output, a bus line or a line of a pair, another interface signal, or the other line of a differential pair. TX and RX, chip selects and SPI data are named from either side and are not compared. All wrong pins of a connector are one finding.

Other checks judge USB connectors, card sockets, Micro HDMI (`CONN-8`), mating pairs of boards (`CONN-13`), debug headers (`CONN-15`) and CAN lines (`SER-12`). There is no built-in pinout yet for HDMI, RJ45 and RS-232 on a DE-9.

**Fix.** Rewire the connector to the standard's table. For a pinout of its own, use a connector that no standard cable fits, or state the pin roles in the project file.

**References.** VESA *DisplayPort Standard*, version 1, revision 1a (2008), tables 4-3 and 4-4, pp. 195-196; PICMG *COM Express Carrier Board Design Guide*, rev. 2.0 (2013), table 25, p. 87 (SATA); the sources of the other pinouts are in their files in `erc_checks/internals`; CiA 303-1, *Cabling and connector pin assignment* (CAN in Automation), by title.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-2` reports on it.

### `lib-2_standard_pinouts`

<div class="berc-sheet" markdown>
![The test schematic lib-2_standard_pinouts](../../assets/schematics/lib-2_standard_pinouts.svg#only-light){ width="2164" }
![The test schematic lib-2_standard_pinouts](../../assets/schematics/lib-2_standard_pinouts-dark.svg#only-dark){ width="2164" }
</div>

```text
  warning    LIB-2 #xts     connector J1 does not follow the Qwiic and STEMMA QT pinout: pin 1 is /SCL, not GND, pin 2 is /SDA, not 3.3V, pin 3 is +3V3, not SDA and pin 4 is GND, not SCL; what is made to the standard and plugged in connects the wrong lines
                            part J1
                            related: net +3V3, net /SCL, net /SDA, net GND, pin J1.1, pin J1.2, pin J1.3, pin J1.4
                            J1.1 by the pinout = GND (derived a 4-pin JST SH connector with SDA, SCL, a supply and a ground)
                            J1.2 by the pinout = 3.3V (derived a 4-pin JST SH connector with SDA, SCL, a supply and a ground)
                            J1.3 by the pinout = SDA (derived a 4-pin JST SH connector with SDA, SCL, a supply and a ground)
                            J1.4 by the pinout = SCL (derived a 4-pin JST SH connector with SDA, SCL, a supply and a ground)
                            fix: wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file
  warning    LIB-2 #gea     connector J3 does not follow the Serial ATA pinout: pin 5 is /SATA_A_RX_P, not RX- and pin 6 is /SATA_A_RX_N, not RX+; what is made to the standard and plugged in connects the wrong lines
                            part J3
                            related: net /SATA_A_RX_N, net /SATA_A_RX_P, pin J3.5, pin J3.6
                            J3.5 by the pinout = RX- (derived symbol or footprint named SATA)
                            J3.6 by the pinout = RX+ (derived symbol or footprint named SATA)
                            fix: wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file
  warning    LIB-2 #46by    connector J6 does not follow the ftdi-uart-6 pinout: pin 3 is /MCU_RX, not VCC, pin 4 is +5V, not TXD and pin 6 is GND, not RTS#; what is made to the standard and plugged in connects the wrong lines
                            part J6
                            related: net +5V, net /MCU_RX, net GND, pin J6.3, pin J6.4, pin J6.6
                            J6.3 by the pinout = VCC (internals ftdi-uart-6 3)
                            J6.4 by the pinout = TXD (internals ftdi-uart-6 4)
                            J6.6 by the pinout = RTS# (internals ftdi-uart-6 6)
                            fix: wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file
  warning    LIB-2 #jtb     connector J7 does not follow the DisplayPort pinout: pin 19 is +3V3, not RTN and pin 20 is GND, not DP_PWR; what is made to the standard and plugged in connects the wrong lines
                            part J7
                            related: net +3V3, net GND, pin J7.19, pin J7.20
                            J7.19 by the pinout = RTN (derived symbol or footprint named DisplayPort)
                            J7.20 by the pinout = DP_PWR (derived symbol or footprint named DisplayPort)
                            fix: wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file
```

<!-- berc:generated-end -->

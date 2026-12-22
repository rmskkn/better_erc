# `USB-20` STM32 UCPD dead-battery pins wired against the port role

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-5, NET-12 |

**Data it needs:** graph, part classes, values, rails.

<!-- berc:facts-end -->

**Looks at.** The CC and DBCC pins of an MCU's UCPD peripheral, the Type-C connector its CC pins reach, and the power around that connector's VBUS.

**What it catches.** A DBCC pin of an STM32 UCPD (G0, G4, L5, U5, H5) left open, on another net, strapped low on a port that sinks VBUS, or tied to its CC line on a port that only sources VBUS.

**Why it matters.** From reset until firmware turns it off, the UCPD presents a dead-battery Rd on each CC pin whose DBCC pin is high. The reference manuals ask for each DBCC pin tied to its own CC pin when dead-battery behaviour is needed, and for both tied to ground otherwise (for example on a source-only port). A sink without the strap shows no Rd while the MCU is unpowered or unflashed: a Type-C source never turns VBUS on, so a board powered from that port never starts. A source-only port with the strap shows Rd while the MCU is in reset or unflashed, so the port looks like a sink to its partner. A DBCC pin left open or on another net makes the Rd follow whatever that pin sees. A dual-role port is treated as a sink here: it must be able to start from VBUS.

**Example.** A board with an STM32G0B1 (two UCPDs) wires both ports right. UCPD1 serves a receptacle through a TCPP01 port protector and 100 Ω resistors; DBCC2 (PA10) is on CC2's net and DBCC1 (PA9) reaches CC1 through 100 kΩ. UCPD2 serves a plug with CC2 (PD2) and DBCC2 (PD3) on one net, and its CC1 and DBCC1 pins (PD0, PD1) are used as GPIOs. The plug's VBUS sits behind a bidirectional switch, so that port may sink and the tie is right.

**How to check.** Find the UCPD pins by name (`UCPD1_CC1`, `UCPD1_DBCC2`, also as a symbol's alternate functions) on fitted ICs. Follow each CC pin through series resistors up to 1 kΩ, ferrites, jumpers and port protectors (`CCn` to `C_CCn`) to a Type-C connector's CC contact; a UCPD whose CC pins reach no Type-C connector is left alone. A DBCC pin is tied when it is on its CC line or one resistor from it, and strapped low when it is on a ground or only pulled down. The port's role comes from its circuit: on-board power that reaches VBUS (a regulator, a load switch, a power-output pin, a MOSFET or switch in front of a rail) or a pull-up on a CC net means it sources; a switch described as bidirectional makes it dual-role; VBUS feeding a regulator or load switch input means it sinks, unless VBUS is itself an on-board rail fed by a regulator with no switch on the way. A line on which a port protector shows Rd itself while unpowered (`dead_battery_rd` in the [part data](../../part-database.md)) needs no strap and is left out. With no evidence either way only an open strap, a strap on another net or the two lines strapped differently is reported.

**Fix.** On a sink or dual-role port, DBCC1 to CC1 and DBCC2 to CC2. On a source-only port, both DBCC pins to GND, and firmware sets the dead-battery disable bit once the UCPD is configured.

**References.** RM0444 (STM32G0x1) Rev 6, §7.3.16 USB PD / dead battery support, p. 237, and §38.4.6, p. 1309. RM0440 (STM32G4) Rev 9, §46.4.6, p. 2063. RM0438 (STM32L5) Rev 8, §51.4.6, p. 1981. RM0456 (STM32U5) Rev 7, §74.4.6, p. 3472. RM0481 (STM32H5) Rev 6, §62.4.6, p. 3019. DS12288 (STM32G474) Rev 6, pinout note 6: a high level on PA9 or PA10 turns on the Rd of PB6 or PB4.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only USB-20` reports on it.

### `usb-20_dead_battery`

<div class="berc-sheet" markdown>
![The test schematic usb-20_dead_battery](../../assets/schematics/usb-20_dead_battery.svg#only-light){ width="1424" }
![The test schematic usb-20_dead_battery](../../assets/schematics/usb-20_dead_battery-dark.svg#only-dark){ width="1424" }
</div>

```text
  error      USB-20 #gnv    Type-C J3 only sources VBUS (U13 drives VBUS; Rp R31 and R32 on CC), but U3 UCPD1's U3.5 (PA9-DBC/UCPD1_DBCC1) is tied to U3.3 (PA8-DB/UCPD1_CC1): in reset or unflashed the MCU shows its dead-battery Rd and the port looks like a sink
                            net /CC1_3, part U3, pin U3.5
                            related: net /VBUS_3, part J3, part R31, part R32, part U13, pin J3.A5, pin U3.3
                            fix: tie both DBCC pins to GND
  error      USB-20 #45b    U7 UCPD1: U7.5 (PA9-DBC/UCPD1_DBCC1) is tied to its CC line but U7.6 (PA10-DBC/UCPD1_DBCC2) is strapped low: an unpowered MCU shows Rd on one CC line only and works in one plug orientation
                            net /CC1_7, part U7, pin U7.5, pin U7.6
                            related: net /VBUS_7, part J7, pin J7.A5, pin U7.3, pin U7.4
                            fix: tie each DBCC pin to its own CC pin for a sink or dual-role port, both to GND for a source-only port
  error      USB-20 #2qp    Type-C J3 only sources VBUS (U13 drives VBUS; Rp R31 and R32 on CC), but U3 UCPD1's U3.6 (PA10-DBC/UCPD1_DBCC2) is tied to U3.4 (PB15-DB/UCPD1_CC2): in reset or unflashed the MCU shows its dead-battery Rd and the port looks like a sink
                            net /CC2_3, part U3, pin U3.6
                            related: net /VBUS_3, part J3, part R31, part R32, part U13, pin J3.A5, pin U3.4
                            fix: tie both DBCC pins to GND
  error      USB-20 #yrv    Type-C J1 sinks VBUS (VBUS feeds U11), but U1 UCPD1's U1.5 (PA9-DBC/UCPD1_DBCC1) is strapped low, not to U1.3 (PA8-DB/UCPD1_CC1): an unpowered or unflashed MCU shows no Rd there and a source never turns VBUS on
                            part U1, pin U1.5
                            related: net /VBUS_1, part J1, part U11, pin J1.A5, pin U1.3
                            fix: tie each DBCC pin to its own CC pin (DBCC1 to CC1, DBCC2 to CC2)
  error      USB-20 #dke    Type-C J1 sinks VBUS (VBUS feeds U11), but U1 UCPD1's U1.6 (PA10-DBC/UCPD1_DBCC2) is strapped low, not to U1.4 (PB15-DB/UCPD1_CC2): an unpowered or unflashed MCU shows no Rd there and a source never turns VBUS on
                            part U1, pin U1.6
                            related: net /VBUS_1, part J1, part U11, pin J1.A5, pin U1.4
                            fix: tie each DBCC pin to its own CC pin (DBCC1 to CC1, DBCC2 to CC2)
  error      USB-20 #81z    U5 UCPD1: U5.5 (PA9-DBC/UCPD1_DBCC1) is not connected while U5.3 (PA8-DB/UCPD1_CC1) goes to Type-C J5: the dead-battery Rd on that CC line is left to chance while the MCU is unpowered
                            part U5, pin U5.5
                            related: net /VBUS_5, part J5, part U15, pin J5.A5, pin U5.3
                            fix: tie each DBCC pin to its own CC pin (DBCC1 to CC1, DBCC2 to CC2)
```

<!-- berc:generated-end -->

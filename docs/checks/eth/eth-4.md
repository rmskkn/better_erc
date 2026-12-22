# `ETH-4` PHY address straps unset, duplicate or 0

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7 |

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The address strap pins of the Ethernet PHYs that the part database describes, with their internal pulls; the resistors, ties, LEDs and other parts on those pins; the MDIO bus of each PHY, across one series resistor.

**What it catches.** An address strap that nothing sets, or that only the internal pull sets beside another part on the line although the datasheet asks for a resistor there; two PHYs on one MDIO bus with the same address; and a PHY strapped to the address that its datasheet gives a special meaning.

**Why it matters.** Every PHY on an MDIO bus answers to its strapped address; two at the same address drive MDIO together and the driver configures both as one. Address 0 differs by family: on the DP83848 a strapped 0 puts the part into MII isolate mode, so it links on the cable but passes no data to the MAC; on the KSZ9031 0 is an ordinary address and explicitly *not* broadcast; other PHYs answer 0 as a broadcast in addition to their own address. The straps sit on data pins (RXD, COL, LED), so whatever else hangs on those pins at reset also sets the address.

**Example.** Two DP83848 on one STM32 MDIO, both with straps left at their defaults (PHYAD0 internal pull-up, PHYAD[4:1] pull-downs: address 1): both answer, reads are the wired combination of two PHYs.

**How to check.** The part database gives the strap pins of each PHY, the address bit each one sets and the side of its internal pull. A pull resistor or a tie to a rail or ground sets the bit, otherwise the internal pull does. The addresses are then compared per MDIO bus, and with the special address (`phy_address_reserved`) of the part. A strap with pulls both ways, with a push-pull output on its line or with an LED that works against its pull has no clear level: the PHY then has no address and is not compared. A single PHY that rests on its internal pulls with nothing else on the pins is not reported, and a PHY without an entry in the part database is not checked.

**Fix.** Strap every PHY explicitly with 2.2 kΩ resistors (SNLA079 §7), give each a distinct non-zero address, write the address on the schematic.

**References.** DP83848C §4.9 (PHYAD straps, address 0 = MII isolate); KSZ9031 §3.10 (PHYAD[2:0], 0h not broadcast); DP83867 §7.5.4 (PHY address configuration); SNLA079 §7.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-4` reports on it.

### `eth-4_phy_address`

<div class="berc-sheet" markdown>
![The test schematic eth-4_phy_address](../../assets/schematics/eth-4_phy_address.svg#only-light){ width="2701" }
![The test schematic eth-4_phy_address](../../assets/schematics/eth-4_phy_address-dark.svg#only-dark){ width="2701" }
</div>

```text
  warning    ETH-4 #zkz     U2 and U3 share one MDIO bus and are all strapped to address 1: they answer together
                            part U2, part U3
                            related: pin U2.42, pin U2.43, pin U2.44, pin U2.45, pin U2.46, pin U3.42, pin U3.43, pin U3.44, pin U3.45, pin U3.46
                            U2.42 (COL/PHYAD0) = high (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U2.43 (RXD_0/PHYAD1) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U2.44 (RXD_1/PHYAD2) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U2.45 (RXD_2/PHYAD3) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U2.46 (RXD_3/PHYAD4) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U3.42 (COL/PHYAD0) = high (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U3.43 (RXD_0/PHYAD1) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U3.44 (RXD_1/PHYAD2) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U3.45 (RXD_2/PHYAD3) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U3.46 (RXD_3/PHYAD4) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            fix: different address straps on each PHY of the bus
                            input in1:3184528cc2051d53
  warning    ETH-4 #115     U8 is strapped to MDIO address 0, which the datasheet gives a special meaning
                            part U8
                            related: part R3, pin U8.42, pin U8.43, pin U8.44, pin U8.45, pin U8.46
                            U8.42 (COL/PHYAD0) = low (R3) (datasheet SNLS266E section 4.9 p. 9)
                            U8.43 (RXD_0/PHYAD1) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U8.44 (RXD_1/PHYAD2) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U8.45 (RXD_2/PHYAD3) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            U8.46 (RXD_3/PHYAD4) = low (internal pull) (datasheet SNLS266E section 4.9 p. 9)
                            special address = 0 (datasheet SNLS266E section 4.9 p. 9, isolated from the MAC (MII isolate mode))
                            fix: straps for another address
                            input in1:9f769134aa86b079
  warning    ETH-4 #nbt     PHY address of U9: only the internal pull sets U9.10 (RXER/PHYAD0) beside the load U10.47 (PB10), and the datasheet asks for a resistor there
                            part U9, pin U9.10
                            related: pin U10.47
                            U9.10 strap = internal pull-down (datasheet DS00002165B table 2-1 p. 7, note 2-3 p. 8)
                            fix: a pull resistor on each address strap, of the value the datasheet gives, to the level of the address wanted
```

ETH-4 also fires on the test schematics of other checks: `boot-9_loaded_straps`.

<!-- berc:generated-end -->

# Ethernet checks

The `ETH` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SNLA079** · TI, *AN-1469 PHYTER Design & Layout Guide*, SNLA079D (rev. April 2013). Magnetics, Bob Smith termination, MII series termination, clock and strap requirements for the DP838xx family; section and table numbers below refer to it. [ti.com/lit/an/snla079e](https://www.ti.com/lit/an/snla079e/snla079e.pdf)
- **SNLA076** · TI, *AN-1405 DP83848 Single 10/100 Mb/s Ethernet Transceiver RMII Mode*, SNLA076A (rev. April 2013). RMII reference clock and the elasticity buffer. [ti.com/lit/an/snla076a](https://www.ti.com/lit/an/snla076a/snla076a.pdf)
- **DP83848C** · TI, *DP83848C/I/VYB/YB PHYTER* datasheet, SNLS266E. Current-mode 10/100 PHY: straps, PHY address, MDIO. [ti.com/lit/ds/symlink/dp83848c](https://www.ti.com/lit/ds/symlink/dp83848c.pdf)
- **DP83867** · TI, *DP83867IR/CR Robust, High Immunity 10/100/1000 Ethernet PHY* datasheet, SNLS484J (rev. June 2026). Voltage-mode gigabit PHY: 4-level straps, RGMII delay, reset timing. [ti.com/lit/ds/symlink/dp83867ir](https://www.ti.com/lit/ds/symlink/dp83867ir.pdf)
- **KSZ9031** · Microchip, *KSZ9031RNX Gigabit Ethernet Transceiver with RGMII Support* datasheet, DS00002117F. [ww1.microchip.com/…/00002117F.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/00002117F.pdf)
- **LAN8720A** · SMSC/Microchip, *LAN8720A/LAN8720Ai Small Footprint RMII 10/100 Ethernet Transceiver* datasheet, rev. 1.4 (Aug 2012). LED/strap sharing, REF_CLK modes, reset. [ww1.microchip.com/…/8720a.pdf](https://ww1.microchip.com/downloads/en/DeviceDoc/8720a.pdf)
- **TPS2378** · TI, *TPS2378 IEEE 802.3at PoE High-Power PD Interface* datasheet, SLVSB99C (rev. July 2015). [ti.com/lit/ds/symlink/tps2378](https://www.ti.com/lit/ds/symlink/tps2378.pdf)
- **RGMII 2.0** · Hewlett-Packard, *Reduced Gigabit Media Independent Interface (RGMII)*, version 2.0 (1 April 2002), archived copy. [web.archive.org/…/RGMIIv2_0_final_hp.pdf](https://web.archive.org/web/20160303171328/http://www.hp.com/rnd/pdfs/RGMIIv2_0_final_hp.pdf)
- **Linux ethernet-controller binding** · the devicetree schema whose comment block explains who adds the RGMII delay and how `phy-mode` says it. [kernel.org/…/ethernet-controller.yaml](https://www.kernel.org/doc/Documentation/devicetree/bindings/net/ethernet-controller.yaml)
- **IEEE 802.3** · *IEEE Standard for Ethernet*, by title: Clause 22 (MII and the MDIO management interface), Clause 33 (DTE power via MDI, i.e. PoE).
- **Wikipedia** · readable overviews: [Media-independent interface](https://en.wikipedia.org/wiki/Media-independent_interface) (MII, RMII, RGMII), [Medium-dependent interface](https://en.wikipedia.org/wiki/Medium-dependent_interface) (pinouts, Auto MDI-X), [Ethernet over twisted pair](https://en.wikipedia.org/wiki/Ethernet_over_twisted_pair), [Power over Ethernet](https://en.wikipedia.org/wiki/Power_over_Ethernet).
- **Ott** · Henry W. Ott, *Electromagnetic Compatibility Engineering* (Wiley, 2009), chapters 3 (grounding) and 12 (digital circuit radiation, common-mode cable radiation).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`ETH-1` Magnetics centre taps terminated for the wrong PHY type (current-mode PHYs want the taps tied to the supply, voltage-mode PHYs want separate taps to ground through capacitors; DP83848C §7.2, KSZ9031 §12), or only two of the four taps terminated on a gigabit design copied from 10/100](eth-1.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-2` RGMII delay: neither the PHY's internal delay strap nor the MAC provides the 2 ns skew, or both do](eth-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-3` MDIO without a pull-up (1.5k-10k)](eth-3.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-4` PHY address straps unset, two PHYs on one MDIO bus with the same address, or address 0 on a PHY that treats it as broadcast](eth-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ETH-5` Unused pairs and centre taps without Bob Smith termination (75 Ω to a 1 nF 2 kV capacitor to chassis), or with it returned to signal ground, on the PHY side, or through a cap below 2 kV](eth-5.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-6` RMII REF_CLK direction wrong: both or neither side sources the 50 MHz](eth-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-7` PHY LED pins that double as configuration straps: the LED and its pull set a mode at reset](eth-7.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ETH-8` MDI pair polarity or pair order against the jack's pinout (Auto-MDIX saves pair swaps, not always polarity)](eth-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-9` PHY crystal tolerance above ±50 ppm](eth-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ETH-10` PoE powered device without isolation of the PD side, or without the classification resistor](eth-10.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-11` RGMII / RMII lines without the series resistors the PHY's reference design uses](eth-11.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-12` PHY reset released before its clock is stable, or with no pull at all](eth-12.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-13` Magnetics not rated for the design: isolation under 1500 Vac, or not PoE-rated where PoE current biases the core](eth-13.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ETH-14` PHY multi-level strap divider computed without the pin's internal pull (9k-40k, ±25 %), with 5 % resistors, or with a capacitor straight on the strap](eth-14.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

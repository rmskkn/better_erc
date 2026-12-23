# `ETH-1` Magnetics centre taps terminated for the wrong PHY type

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-5 |

**Missing:** whether the feeding rail is the PHY's analog supply.

**Data it needs:** graph, part classes, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Ethernet PHYs whose part data says where the transformer's centre taps go, the transformer or jack on their line pins, and what a direct current reaches from its centre taps on the PHY's side. The taps come from the part data of the magnetics, else from their names (`TXCT` beside `TX+` and `TX-`).

**What it catches.** The PHY-side centre taps of the Ethernet transformer wired the way a different kind of PHY wants them, or only two of four taps handled on a gigabit design.

**Why it matters.** The two driver families need opposite things. A *current-mode* driver (DP83848, LAN8720A, LAN8740A) only sinks current: the line is biased from outside, through the centre tap tied to the PHY's analog supply (DP83848C §7.2, typical application: "center tap is pulled to VDD"). A *voltage-mode* driver (KSZ9031, DP83867) sets the common-mode voltage itself: each centre tap must go to ground through its own capacitor and to nothing else, because the four pairs can sit at different common-mode voltages depending on the link speed (KSZ9031 §12.0). Swap them and a current-mode PHY transmits nothing (no bias), while a voltage-mode PHY fights a supply on its outputs. Taps tied together on a gigabit board copied from a 10/100 one short the pairs' common modes.

**Example.** A design moves from a LAN8720A (10/100, current mode) to a KSZ9031 (gigabit, voltage mode) and keeps the old magnetics block: centre taps joined and fed from 3.3 V through a ferrite. Gigabit link fails or flaps; 100 Mbit/s may even come up, which hides the fault.

**How to check.** The datasheet of the PHY says which way it is. For a current-mode PHY every tap must reach a supply rail, directly or through resistors, ferrites or inductors. For a voltage-mode PHY a tap must reach no rail and no ground, share its net with no other tap, and have a capacitor to ground. Taps with the same fault make one finding. A tap that another active part may drive is not judged, nor is a PHY or a transformer whose taps the part data and the pin names do not tell. Which rail feeds a current-mode PHY's taps is not compared with its analog supply.

**Fix.** Follow the PHY's datasheet: separate 100 nF per tap to ground for voltage-mode PHYs, a common tap to the analog supply with its decoupling for current-mode ones; pick magnetics with separate tap pins for gigabit.

**References.** KSZ9031 §12.0 (voltage-mode drivers, separate taps through 0.1 µF to ground); DP83867 §9.2.1.1 (Figure 9-2 note A: each PHY-side tap isolated, decoupled to ground); DP83848C §7.2 (typical application: centre tap pulled to VDD).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-1` reports on it.

### `eth-1_centre_taps`

<div class="berc-sheet" markdown>
![The test schematic eth-1_centre_taps](../../assets/schematics/eth-1_centre_taps.svg#only-light){ width="2184" }
![The test schematic eth-1_centre_taps](../../assets/schematics/eth-1_centre_taps-dark.svg#only-dark){ width="2184" }
</div>

```text
  error      ETH-1 #fvd     centre taps of the magnetics T2 on the side of the Ethernet PHY U2: T2.2 (CTD) and T2.7 (CRD) without a supply, and the line drivers get their bias through the centre taps
                            part U2, pin T2.2, pin T2.7
                            related: part T2
                            centre taps for U2 = to the analog supply (datasheet DS00002165B figure 3-18 p. 39, section 7.1 p. 71)
                            centre tap pins = T2.2 (CTD) and T2.7 (CRD) (datasheet 749010012A schematic p. 1, no current rating for PoE among the properties p. 2)
                            fix: the centre taps on the side of the PHY to the analog supply, as the datasheet of U2 shows
  error      ETH-1 #rn7     centre taps of the magnetics T4 on the side of the Ethernet PHY U4: T4.1 (CD1), T4.4 (CD2), T4.7 (CD3) and T4.10 (CD4) tied together, and the pairs can be at different common-mode voltages
                            part U4, pin T4.1, pin T4.4, pin T4.7, pin T4.10
                            related: part T4
                            centre taps for U4 = each through a capacitor of its own to ground (datasheet SNLS484J figure 9-2 note A p. 115)
                            centre tap pins = T4.1 (CD1), T4.4 (CD2), T4.7 (CD3) and T4.10 (CD4) (datasheet 749020023A schematic p. 1, no PoE rating among the properties p. 2)
                            fix: the centre taps on the side of the PHY each through a capacitor of its own to ground, as the datasheet of U4 shows
  error      ETH-1 #b3k     centre taps of the magnetics T5 on the side of the Ethernet PHY U5: T5.7 (CD3) and T5.10 (CD4) without a capacitor to ground
                            part U5, pin T5.7, pin T5.10
                            related: part T5, pin T5.1, pin T5.4
                            centre taps for U5 = each through a capacitor of its own to ground (datasheet DS00002117F section 12.0 p. 67)
                            centre tap pins = T5.1 (CD1), T5.4 (CD2), T5.7 (CD3) and T5.10 (CD4) (datasheet 749020023A schematic p. 1, no PoE rating among the properties p. 2)
                            fix: the centre taps on the side of the PHY each through a capacitor of its own to ground, as the datasheet of U5 shows
  error      ETH-1 #srt     centre taps of the magnetics T5 on the side of the Ethernet PHY U5: T5.1 (CD1) and T5.4 (CD2) on a supply, and the voltage-mode drivers set the common-mode voltage of each pair themselves (+3V3)
                            part U5, pin T5.1, pin T5.4
                            related: net +3V3, part T5, pin T5.7, pin T5.10
                            centre taps for U5 = each through a capacitor of its own to ground (datasheet DS00002117F section 12.0 p. 67)
                            centre tap pins = T5.1 (CD1), T5.4 (CD2), T5.7 (CD3) and T5.10 (CD4) (datasheet 749020023A schematic p. 1, no PoE rating among the properties p. 2)
                            fix: the centre taps on the side of the PHY each through a capacitor of its own to ground, as the datasheet of U5 shows
```

<!-- berc:generated-end -->

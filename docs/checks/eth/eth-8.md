# `ETH-8` MDI pair polarity or order against the jack

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-10, NET-7 |

**Missing:** Auto-MDIX strapped off; the contacts of jacks without part data.

**Data it needs:** graph, part classes, values, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Ethernet PHYs whose part data names their pairs, and the way of each line over chokes, beads, ties and series resistors of up to 22 Ω to the magnetics. For magnetics with part data: the windings, and for a separate transformer the contacts of the RJ45 behind it. For a jack without part data: its pin names, such as `TD+` and `TD-`.

**What it catches.** A pair that is split over two pairs of the cable, a pair on contacts that Auto-MDIX does not exchange it with, and a pair with its two lines exchanged.

**Why it matters.** Auto-MDIX exchanges pair 1/2 with 3/6, and on gigabit PHYs also 4/5 with 7/8. It covers nothing else. A split pair (its two lines on two twisted pairs of the cable) does not link at all, or only on short cables. A 10/100 PHY on contacts 4/5 or 7/8 finds no partner. 100BASE-TX does not depend on the polarity, but 10BASE-T does: a PHY corrects the polarity of what it receives, so an exchanged transmit pair works only where the PHY at the other end corrects it. Jacks with magnetics hide the mapping inside, and jacks that look the same differ.

**Example.** The PoE and non-PoE versions of a magjack have incompatible pinouts: a footprint shared by the two MPNs only works for one of them.

**How to check.** Follow each pair of the PHY through the transformer to the contacts of the jack and compare with 1/2, 3/6, 4/5 and 7/8. An exchange of the first two pairs, or of the last two, is allowed: Auto-MDIX undoes it. It is not checked whether a strap switches Auto-MDIX off. A line that reaches no magnetics, or several, is not judged. For a jack known only by its pin names, the check compares the split and the polarity, because the names do not give the contacts. The 22 Ω (`max_series`) is a chosen value, not a figure of a standard.

**Fix.** Route each pair to its standard contacts, with the positive line on the lower number. Check every alternate jack against the footprint pin by pin.

**References.** DP83848C §6.5.1.3.7 (10BASE-T polarity detection and correction), §6.3.2 (Auto-MDIX); LAN8720A §3.1.4.2 (10M receive polarity), §3.3 (HP Auto-MDIX); KSZ9031RNX §3.3, table 3-1 (pairs exchanged by MDI/MDI-X), §3.4 (pair order and polarity in 1000BASE-T); DP83867 §7.4.3.9 (Auto-MDIX); Wikipedia, Medium-dependent interface "Automatic MDI-X".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-8"]`, or for one run with `--set ETH-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-8.max_series` | 22 ohm | the largest resistor in series with a line that the line is followed through |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-8` reports on it.

### `eth-8_pair_order`

<div class="berc-sheet" markdown>
![The test schematic eth-8_pair_order](../../assets/schematics/eth-8_pair_order.svg#only-light){ width="3775" }
![The test schematic eth-8_pair_order](../../assets/schematics/eth-8_pair_order-dark.svg#only-dark){ width="3775" }
</div>

```text
  warning    ETH-8 #gvn     Ethernet PHY U3 on J3: the two lines of a pair are exchanged: U3.1 TXP reaches contact 2 of J3 and U3.2 TXN reaches contact 1 of J3; 10BASE-T then works only where the receiver at the other end corrects the polarity, and Auto-MDIX does not
                            part U3, pin U3.1, pin U3.2
                            related: part J3, pin J3.1, pin J3.2
                            pairs of the PHY = TXP, TXN, RXP, RXN (datasheet DS00002165B figure 3-18 p. 39, section 7.1 p. 71)
                            pairs of the transformer = 1/2 to 1/2, 3/6 to 3/6 (datasheet ARJM11-G schematic 009 p. 16, 100Base-T part numbers p. 4, without PoE)
                            fix: exchange the two lines, or note on the sheet that the polarity is reversed on purpose
  warning    ETH-8 #j41     Ethernet PHY U4 on J4: a pair is split over two pairs of the cable: U4.1 TXP reaches contact 1 of J4, U4.2 TXN reaches contact 3 of J4, U4.3 RXP reaches contact 2 of J4 and U4.4 RXN reaches contact 6 of J4; the link does not come up, or fails on a longer cable
                            part U4, pin U4.1, pin U4.2, pin U4.3, pin U4.4
                            related: part J4, pin J4.1, pin J4.2, pin J4.3, pin J4.6
                            pairs of the PHY = TXP, TXN, RXP, RXN (datasheet DS00002165B figure 3-18 p. 39, section 7.1 p. 71)
                            pairs of the transformer = 1/2 to 1/2, 3/6 to 3/6 (datasheet ARJM11-G schematic 009 p. 16, 100Base-T part numbers p. 4, without PoE)
                            fix: both lines of each pair on one pair of the cable: contacts 1 and 2, 3 and 6, 4 and 5, 7 and 8
  warning    ETH-8 #pw7     Ethernet PHY U5 on J5: the two lines of a pair are exchanged: U5.3 RXP reaches J5.4 RD- and U5.4 RXN reaches J5.3 RD+; 10BASE-T then works only where the receiver at the other end corrects the polarity, and Auto-MDIX does not (estimate)
                            part U5, pin U5.3, pin U5.4
                            related: part J5, pin J5.3, pin J5.4
                            pairs of the PHY = TXP, TXN, RXP, RXN (datasheet DS00002165B figure 3-18 p. 39, section 7.1 p. 71)
                            pairs of the transformer = by the pin names of its symbol (assumed pins named as a pair are the ends of one winding)
                            fix: exchange the two lines, or note on the sheet that the polarity is reversed on purpose
  warning    ETH-8 #srk     Ethernet PHY U7 on T2: a pair is on the wrong pair of the cable: U7.1 TXP reaches contact 4 of J7, U7.2 TXN reaches contact 5 of J7, U7.3 RXP reaches contact 7 of J7 and U7.4 RXN reaches contact 8 of J7; Auto-MDIX exchanges only pair 1/2 with 3/6 and pair 4/5 with 7/8
                            part U7, pin U7.1, pin U7.2, pin U7.3, pin U7.4
                            related: part J7, part T2, pin J7.4, pin J7.5, pin J7.7, pin J7.8, pin T2.1, pin T2.3, pin T2.6, pin T2.8
                            pairs of the PHY = TXP, TXN, RXP, RXN (datasheet DS00002165B figure 3-18 p. 39, section 7.1 p. 71)
                            pairs of the transformer = 1/3 to 16/14, 6/8 to 11/9 (datasheet 749010012A schematic p. 1, no current rating for PoE among the properties p. 2)
                            fix: the pairs in the order of the contacts 1/2, 3/6, 4/5 and 7/8
```

<!-- berc:generated-end -->

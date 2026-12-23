# `ETH-2` RGMII delay missing or doubled

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | hard, depends on NET-7, CFG-2 |

**Missing:** the length of the clock trace; only the DP83867 and KSZ9031 have delay data.

**Data it needs:** graph, part classes, values, rails, signal following, part data, project file: parts.rgmii_delay.

<!-- berc:facts-end -->

**Looks at.** The straps of Ethernet PHYs that select the RGMII delays, the delays that the part data gives for them, and the side that the project file names for the delay.

**What it catches.** An RGMII link where nobody adds the ~2 ns clock-to-data skew (no PHY internal delay, no MAC delay, no long clock trace), or where two of them do.

**Why it matters.** RGMII transmits clock and data edge-aligned at the source; the receiver needs the clock shifted by about 1.5-2 ns to sample in the middle of the data eye (RGMII 2.0 §3.3, Table 2: TskewR 1-2.6 ns at the receiver). Version 2.0 allows the delay inside the transmitter ("RGMII-ID"). With no delay the receiver samples on the edge; with two delays (PHY strap and MAC both on) it samples 4 ns late, which at 125 MHz is the next bit's edge. Either way the link comes up and drops packets or only works at 100 Mbit/s, where the timing is ten times looser.

**Example.** A DP83867 strapped for RX and TX clock shift (Table 7-9) on an SoC whose devicetree says `phy-mode = "rgmii-id"`: Linux asks the PHY driver for internal delay too, or the MAC adds its own, and the delays add. The Linux binding says outright that these modes "are frequently used wrongly".

**How to check.** State which side delays the clocks in the project file. The value is `phy`, `mac`, or `trace`, for both directions or for each. `tx` is the direction from the MAC to the PHY:

```toml
[parts.U1]
rgmii_delay = "phy"

[parts.U2]
rgmii_delay = { tx = "mac", rx = "phy" }
```

The check computes the voltage at each strap pin from its resistors and the pull inside the PHY, reads the mode from the datasheet's table, and gets the delay that the PHY has after reset. For `phy`, that delay must be within 1.0 to 2.6 ns, the limits of RGMII 2.0. For `mac` and `trace`, the other side adds at least 1.5 ns, so that the delay of the PHY must keep the sum below 2.6 ns.

A PHY with such data and no `rgmii_delay` gets a note that names the missing key. A strap with an LED, with a resistor of unknown value, or with another part that drives it is not judged. The check does not measure the length of a clock trace. It also does not know the registers of the PHY: if your firmware sets the delay there, waive the finding.

**Fix.** Decide once per direction who adds the delay, write it on the schematic next to the PHY, and make the straps, the MAC setting and the devicetree `phy-mode` agree.

**References.** RGMII 2.0 §3.3 and Table 2 (TskewR, note 1: clock trace delay 1.5-2.0 ns; note 4: RGMII-ID); DP83867 §6.9 note 2, §7.4.1.1, Table 7-9 (RGMII clock skew straps); KSZ9031 features (on-chip delay per RGMII v2.0); Linux ethernet-controller binding (`rgmii`, `rgmii-id`, `rgmii-rxid`, `rgmii-txid`).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-2"]`, or for one run with `--set ETH-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-2.min_delay` | 1 ns | the least delay of the clock against the data at the receiver (TskewR of RGMII 2.0) |
| `ETH-2.max_delay` | 2.6 ns | the largest delay of the clock against the data at the receiver (TskewR of RGMII 2.0) |
| `ETH-2.other_delay` | 1.5 ns | the least delay that a MAC or a longer clock trace adds (RGMII 2.0, note 1 of table 2) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-2` reports on it.

### `eth-2_rgmii_delay`

```text
  warning    ETH-2 #q9q     RGMII link of U1: the MAC delays the transmit clock and the PHY adds 2 ns more and the MAC delays the receive clock and the PHY adds 2 ns more. The receiver wants its clock 1 to 2.6 ns after the data
                            part U1
                            related: pin U1.39, pin U1.40, pin U1.45, pin U1.46
                            delay of the transmit clock = mac (project eth-2_rgmii_delay.berc.toml parts.U1.rgmii_delay)
                            tx delay of the PHY out of reset = 2 ns (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 44, table 7-9 p. 45)
                            delay of the receive clock = mac (project eth-2_rgmii_delay.berc.toml parts.U1.rgmii_delay)
                            rx delay of the PHY out of reset = 2 ns (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 44, table 7-10 p. 45)
                            min_delay = 1 ns (derived ETH-2 default)
                            max_delay = 2.6 ns (derived ETH-2 default)
                            fix: one side that delays each clock: change the PHY's straps, or the MAC's setting with the devicetree's phy-mode; if the firmware sets the PHY's delay registers, waive this
                            input in1:f58a7eb7bf1804ab
  warning    ETH-2 #y8j     RGMII link of U3: the PHY is to delay the transmit clock and adds nothing, so that no side does and the PHY is to delay the receive clock and adds nothing, so that no side does. The receiver wants its clock 1 to 2.6 ns after the data
                            part U3
                            related: pin U3.39, pin U3.40, pin U3.45, pin U3.46
                            delay of the transmit clock = phy (project eth-2_rgmii_delay.berc.toml parts.U3.rgmii_delay)
                            tx delay of the PHY out of reset = 0 ns (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 44, table 7-9 p. 45)
                            delay of the receive clock = phy (project eth-2_rgmii_delay.berc.toml parts.U3.rgmii_delay)
                            rx delay of the PHY out of reset = 0 ns (datasheet SNLS484J table 7-5 p. 42, table 7-6 p. 44, table 7-10 p. 45)
                            min_delay = 1 ns (derived ETH-2 default)
                            max_delay = 2.6 ns (derived ETH-2 default)
                            fix: one side that delays each clock: change the PHY's straps, or the MAC's setting with the devicetree's phy-mode; if the firmware sets the PHY's delay registers, waive this
                            input in1:d010f166e1deab53
```

<!-- berc:generated-end -->

# `ETH-6` RMII REF_CLK direction wrong

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-7, NET-12 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The reference clock pins of the Ethernet PHYs that the part database describes, the straps that choose RMII and the direction of the clock, and every pin on the line of the clock: oscillators, and the `REF_CLK` input of the MCU from the vendor's pin data.

**What it catches.** An RMII link where two parts drive the 50 MHz reference clock on one line, and one where a PHY or an MCU waits for the clock and no part on its line gives 50 MHz.

**Why it matters.** RMII times everything, both directions, from one 50 MHz ±50 ppm clock that comes from the MAC, the PHY or a separate oscillator (SNLA076 §3.1). Two outputs on the net fight; no source means no Ethernet at all. Several PHYs choose the direction with a strap that shares a pin with something else, so the direction is easy to get wrong without anyone drawing it.

**Example.** STM32F4 with a LAN8720A and a 25 MHz crystal on the PHY. The design intends REF_CLK Out mode (the PHY makes 50 MHz from the crystal), which needs nINTSEL strapped low; the strap is left to its internal pull-up, so the PHY is in REF_CLK In mode and waits for a 50 MHz clock that nobody drives. Its pin is nINT, an interrupt output, wired to the MCU's ETH_RMII_REF_CLK.

**How to check.** The straps say whether the PHY is in RMII mode and whether it gives the clock or takes it. The line is followed through series parts of up to 1 kΩ (`max_series`). Two sources on it (a PHY that gives the clock, an oscillator) are reported. An input is reported when every pin on its line is known and none gives 50 MHz; a 25 MHz crystal or oscillator on the input of a PHY that expects 50 MHz is such a case. A connector, a clock buffer or an MCU pin with a clock output on the line may be the source, so the line is not reported. A strap without a clear level leaves the PHY out. The 1 kΩ is a chosen value, not a figure of a standard.

**Fix.** Pick one source, strap the PHY accordingly (LAN8720A: nINTSEL low for REF_CLK Out), and write the direction on the schematic.

**References.** SNLA076 §3.1 (REF_CLK 50 MHz ±50 ppm, sourced by MAC or external); LAN8720A §3.7.4 and Table 3.6 (nINTSEL, REF_CLK In / Out mode), §5.3.1-5.3.2; Wikipedia, Media-independent interface "Reduced media-independent interface".

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-6"]`, or for one run with `--set ETH-6.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-6.max_series` | 1000 ohm | most resistance between a clock source and the pin it feeds; more is a pull or a divider |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-6` reports on it.

### `eth-6_ref_clk_direction`

<div class="berc-sheet" markdown>
![The test schematic eth-6_ref_clk_direction](../../assets/schematics/eth-6_ref_clk_direction.svg#only-light){ width="2257" }
![The test schematic eth-6_ref_clk_direction](../../assets/schematics/eth-6_ref_clk_direction-dark.svg#only-dark){ width="2257" }
</div>

```text
  error      ETH-6 #p11     RMII reference clock: nothing gives U1.24 (PA1) and U2.5 (XTAL1/CLKIN) the 50 MHz, and the PHY is not strapped to make it
                            pin U1.24, pin U2.5
                            reference clock pin = as strapped (datasheet DS00002165B table 2-5 p. 10, table 3-6 p. 28)
                            reference clock pin = as strapped (datasheet DS00002165B table 3-6 p. 28, section 3.7.4.1 p. 29)
                            fix: a 50 MHz oscillator to the PHY and the MAC, or, where the PHY can make the clock, its strap at that level
  error      ETH-6 #4x1     RMII reference clock: U7.14 (~{INT}/REFCLKO) and Y5.3 (OUT) drive one line against each other
                            pin U7.14, pin Y5.3
                            reference clock pin = as strapped (datasheet DS00002165B table 2-5 p. 10, table 3-6 p. 28)
                            reference clock pin = as strapped (datasheet DS00002165B table 3-6 p. 28, section 3.7.4.1 p. 29)
                            fix: one source: the PHY strapped to take the clock, or the other source removed
  error      ETH-6 #g6w     RMII reference clock: nothing gives U8.5 (XTAL1/CLKIN) the 50 MHz, and the PHY is not strapped to make it; Y6.3 (OUT) gives 25 MHz
                            pin U8.5
                            related: pin Y6.3
                            reference clock pin = as strapped (datasheet DS00002165B table 2-5 p. 10, table 3-6 p. 28)
                            reference clock pin = as strapped (datasheet DS00002165B table 3-6 p. 28, section 3.7.4.1 p. 29)
                            fix: a 50 MHz oscillator to the PHY and the MAC, or, where the PHY can make the clock, its strap at that level
```

<!-- berc:generated-end -->

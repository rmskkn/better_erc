# `ETH-9` PHY crystal tolerance above ±50 ppm

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** The stated frequency error of the crystal or oscillator on the clock pins of an Ethernet PHY or switch.

**What it catches.** A crystal or oscillator on a PHY's clock input (or on the RMII REF_CLK) whose frequency tolerance plus stability is looser than ±50 ppm.

**Why it matters.** The PHY receives data clocked by the far end's crystal and hands it over in its own clock domain through an elasticity buffer; the buffer is sized for both ends within ±50 ppm. At ±100 ppm the longest frame that crosses without overrun or underrun halves (SNLA076 Table 5: 2400 bytes at ±50 ppm, 1200 at ±100 ppm with the shortest buffer), so full-size and jumbo frames get dropped with CRC errors against a partner at the other end of the tolerance, and nothing fails on the bench with two boards of the same batch.

**Example.** A 50 MHz ±50 ppm oscillator on the RMII clock of a LAN8740A is inside the budget. A cheap 25 MHz crystal "±30 ppm tolerance, ±50 ppm over temperature" adds up to ±80 ppm before ageing.

**How to check.** better_erc (`erc_checks/src/eth/eth_9.rs`) takes the parts with an MDIO pin that are not MCUs, and the crystal on their clock pins or the oscillator that drives them, directly or through series parts (`NET-7`). The error is what the crystal states: fields such as `Tolerance`, `Stability` and `Ageing`, else its part data (`CFG-5`), else the ppm or percent figures in its value and description, where a first figure counts as tolerance and a second as stability. A crystal's figures are added up. Of an oscillator's figures only the largest counts, since they overlap.

The limit is the PHY's `clock_error_max` from the part database, or `clock_tolerance` if it has none. A crystal that states no error is not judged, and a figure it leaves out counts as zero, so a finding never rests on a guess.

**Fix.** A crystal or oscillator specified at ±50 ppm total over temperature and ageing, with the load capacitance the PHY datasheet asks for.

**References.** SNLA079 §10.1, Tables 1-2 (±50 ppm crystal and oscillator); SNLA076 §4.3, Table 5 (elasticity buffer packet size at ±50 / ±100 ppm); LAN8720A Table 5.13 (crystal specifications), CLKIN ±50 ppm.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-9"]`, or for one run with `--set ETH-9.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-9.clock_tolerance` | 0.00005 | largest clock error of an Ethernet PHY whose part data gives none, as a fraction: 0.00005 is 50 ppm (TI SNLA079 section 10.1) |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-9` reports on it.

### `eth-9_phy_crystal_tolerance`

<div class="berc-sheet" markdown>
![The test schematic eth-9_phy_crystal_tolerance](../../assets/schematics/eth-9_phy_crystal_tolerance.svg#only-light){ width="2409" }
![The test schematic eth-9_phy_crystal_tolerance](../../assets/schematics/eth-9_phy_crystal_tolerance-dark.svg#only-dark){ width="2409" }
</div>

```text
  warning    ETH-9 #s5f     crystal Y1 may be off by ±105 ppm (±50 ppm at 25 °C, ±50 ppm over temperature, ±5 ppm ageing), but Ethernet PHY U1 at U1.4 (XTAL2) and U1.5 (XTAL1/CLKIN) allows ±50 ppm in total
                            part U1, part Y1
                            related: pin U1.4, pin U1.5
                            clock error allowed by Ethernet PHY U1 = ±50 ppm (partdb builtin:microchip/lan8720a.toml LAN8720A)
                            Y1 error, at 25 °C = ±50 ppm (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y1 error, over temperature = ±50 ppm (partdb builtin:ecs/ecx-32.toml ECX-32)
                            Y1 error, ageing = ±5 ppm (partdb builtin:ecs/ecx-32.toml ECX-32)
                            fix: a crystal or oscillator whose tolerance, drift and ageing add up to no more than the limit
                            input in1:ae8ab25334f1f9b0
  warning    ETH-9 #wwb     oscillator X1 may be off by ±100 ppm, but Ethernet PHY U3 at U3.5 (XTAL1/CLKIN) allows ±50 ppm in total
                            part U3, part X1
                            related: pin U3.5
                            clock error allowed by Ethernet PHY U3 = ±50 ppm (partdb builtin:microchip/lan8720a.toml LAN8720A)
                            X1 error, stated = ±100 ppm (sch eth-9_phy_crystal_tolerance.kicad_sch)
                            fix: a crystal or oscillator whose tolerance, drift and ageing add up to no more than the limit
                            input in1:6a1ad7ae9479cdaa
```

<!-- berc:generated-end -->

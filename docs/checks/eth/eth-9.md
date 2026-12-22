# `ETH-9` PHY crystal tolerance above ±50 ppm

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on CFG-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Crystal / oscillator ppm (value field or MPN), PHY clock pins.

**What it catches.** A crystal or oscillator on a PHY's clock input (or on the RMII REF_CLK) whose frequency tolerance plus stability is looser than ±50 ppm.

**Why it matters.** The PHY receives data clocked by the far end's crystal and hands it over in its own clock domain through an elasticity buffer; the buffer is sized for both ends within ±50 ppm. At ±100 ppm the longest frame that crosses without overrun or underrun halves (SNLA076 Table 5: 2400 bytes at ±50 ppm, 1200 at ±100 ppm with the shortest buffer), so full-size and jumbo frames get dropped with CRC errors against a partner at the other end of the tolerance, and nothing fails on the bench with two boards of the same batch.

**Example.** A 50 MHz ±50 ppm oscillator on the RMII clock of a LAN8740A is inside the budget. A cheap 25 MHz crystal "±30 ppm tolerance, ±50 ppm over temperature" adds up to ±80 ppm before ageing.

**How to check.** Find the crystal or oscillator on the PHY clock pins or the REF_CLK net (`NET-7`), take tolerance, stability and ageing from the value or MPN (part data, `CFG-5`), and compare their sum to ±50 ppm.

**Fix.** A crystal or oscillator specified at ±50 ppm total over temperature and ageing, with the load capacitance the PHY datasheet asks for.

**References.** SNLA079 §10.1, Tables 1-2 (±50 ppm crystal and oscillator); SNLA076 §4.3, Table 5 (elasticity buffer packet size at ±50 / ±100 ppm); LAN8720A Table 5.13 (crystal specifications), CLKIN ±50 ppm.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->

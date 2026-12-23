# `ETH-11` RGMII / RMII lines without series resistors

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7 |

**Missing:** MAC-driven lines; PHYs without series resistor data.

**Data it needs:** graph, part classes, rails, part data.

<!-- berc:facts-end -->

**Looks at.** The outputs to the MAC of the Ethernet PHYs whose datasheet recommends a series resistor there, as the part data lists them, and the pins of other ICs on the same net.

**What it catches.** RMII, MII or RGMII outputs (clocks and data, both directions) connected straight from driver to receiver where the PHY's reference design puts a series resistor at the source.

**Why it matters.** These are fast CMOS edges on traces of several centimetres; without source termination they ring and overshoot, which costs timing margin on the clock and radiates. TI recommends 50 Ω series termination on all MII outputs, including the clocks and the receive data. PHYs with integrated output termination do not need them, hence a suggestion, not a warning.

**Example.** An STM32H7 RMII bus to a LAN8742A routed over 8 cm with no series parts: the 50 MHz REF_CLK and the data lines ring well past the 3.3 V rail on every edge, and their harmonics show up in the emissions scan; 22-33 Ω at each driver, close to the pin, damps both.

**How to check.** An output on one net with a pin of another IC has no resistor in series. All such outputs of a PHY make one finding. A PHY whose part data names no series resistor is not checked, for example one that terminates inside. The lines that the MAC drives are not checked.

**Fix.** 22-50 Ω series resistors at each output (the PHY's reference design value), placed at the driver; 0 Ω footprints if unsure.

**References.** SNLA079 §5.1 (50 Ω series termination on MII outputs), §5.2 (trace length); Johnson & Graham, *High-Speed Digital Design* (Prentice Hall, 1993), chapter 6 (terminations).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-11` reports on it.

### `eth-11_series_resistors`

<div class="berc-sheet" markdown>
![The test schematic eth-11_series_resistors](../../assets/schematics/eth-11_series_resistors.svg#only-light){ width="1349" }
![The test schematic eth-11_series_resistors](../../assets/schematics/eth-11_series_resistors-dark.svg#only-dark){ width="1349" }
</div>

```text
  suggestion ETH-11 #8qr    Ethernet PHY U1: U1.38 (RX_CLK) and U1.43 (RXD_0/PHYAD1) go straight to U2, and the datasheet recommends 50 Ω in series at each of these outputs
                            part U1, pin U1.38, pin U1.43
                            related: part U2, pin U2.5, pin U2.6
                            series resistor = 50 Ω (datasheet SNLS266E section 7.2.2.1.1 p. 72, recommended for all MII outputs)
                            fix: a resistor of about 50 Ω in series at each output, next to the PHY
```

<!-- berc:generated-end -->

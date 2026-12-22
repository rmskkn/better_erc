# `RF-6` Radio crystal or TCXO tolerance looser than the radio requires

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on CFG-5 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data. **Folds in:** [`CLK-19`](../clk/clk-19.md).

<!-- berc:facts-end -->

**Looks at.** The stated frequency error of the crystal or TCXO on a radio's clock pins, and the limit in the radio's part data.

**What it catches.** The reference crystal or TCXO of a radio whose total frequency error (initial tolerance plus temperature drift plus ageing plus load pulling) is wider than what that radio and its protocol allow.

**Why it matters.** The radio's carrier is synthesised from the crystal, so a 20 ppm crystal error is a 20 ppm carrier error: 48 kHz at 2.4 GHz. Every protocol bounds that (TI quotes ±40 ppm for Bluetooth LE and 802.15.4), and some chips ask for much tighter: Espressif wants ±10 ppm on the ESP32-C3's 40 MHz crystal. Narrow-band LoRa at high spreading factor tolerates only ±50 ppm between transmitter and receiver at SF12, and Semtech expects about ±30 ppm on the end device over all conditions and lifetime. Out of budget, links work on the bench at 25 °C and drop in the cold or after a year. The generic `CLK-19` checks crystals in general; this one uses the radio's budget.

**Example.** A 40 MHz 3225 crystal with ±20 ppm initial tolerance and ±30 ppm over temperature on an ESP32-C3: in total far outside the ±10 ppm Espressif asks for, and Wi-Fi connections fail at temperature extremes. On an SX1262 LoRaWAN node running SF12, a cheap crystal instead of the TCXO the reference design uses.

**How to check.** better_erc (`erc_checks/src/rf/rf_6.rs`) takes the parts with an antenna pin and the crystal or oscillator on their clock pins. The error is what the crystal states: fields such as `Tolerance`, `Stability` and `Ageing`, else its part data (`CFG-5`), else the ppm or percent figures in its value and description, where a first figure counts as tolerance and a second as stability. A crystal's figures are added up. Of an oscillator's figures only the largest counts, since they overlap.

The limit comes from the part database (`CFG-5`). `clock_error_max` is held against the total, and `clock_tolerance_max` against the error at 25 °C alone, for a datasheet that limits only that. A radio without either is not judged. A crystal that states no error is not judged, and a figure it leaves out counts as zero, so a finding never rests on a guess. Load pulling is not counted.

**Fix.** A tighter crystal, a TCXO (SX126x drives one from DIO3), or load capacitors trimmed on the real board to take the initial offset out.

**References.** ESP32-C3 HDG §1.3.5; SWRA495L §3.2 (Equation 9), §3.2.1 (±40 ppm for BLE and 802.15.4); SX1261/2 DS §3.4 (±30 ppm LoRaWAN), Table 3-8 (FERR_L), §4.1.4 (TCXO control block).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RF-6` reports on it.

### `rf-6_radio_crystal_tolerance`

<div class="berc-sheet" markdown>
![The test schematic rf-6_radio_crystal_tolerance](../../assets/schematics/rf-6_radio_crystal_tolerance.svg#only-light){ width="2249" }
![The test schematic rf-6_radio_crystal_tolerance](../../assets/schematics/rf-6_radio_crystal_tolerance-dark.svg#only-dark){ width="2249" }
</div>

```text
  warning    RF-6 #h8d      crystal Y1 may be off by ±20 ppm at 25 °C, but radio U1 at U1.29 (XTAL_N) and U1.30 (XTAL_P) allows ±10 ppm at 25 °C
                            part U1, part Y1
                            related: pin U1.29, pin U1.30
                            clock error allowed by radio U1 = ±10 ppm (partdb builtin:espressif/esp32-c3.toml ESP32-C3)
                            Y1 error, at 25 °C = ±20 ppm (sch rf-6_radio_crystal_tolerance.kicad_sch)
                            fix: a tighter crystal, or a TCXO where the radio takes one
                            input in1:6fb1f0376bde24b8
  warning    RF-6 #hdn      crystal Y3 may be off by ±60 ppm (±30 ppm at 25 °C, ±30 ppm over temperature), but radio U3 at U3.37 (XC1) and U3.38 (XC2) allows ±40 ppm in total
                            part U3, part Y3
                            related: pin U3.37, pin U3.38
                            clock error allowed by radio U3 = ±40 ppm (partdb builtin:nordic/nrf51822.toml nRF51822)
                            Y3 error, at 25 °C = ±30 ppm (sch rf-6_radio_crystal_tolerance.kicad_sch)
                            Y3 error, over temperature = ±30 ppm (sch rf-6_radio_crystal_tolerance.kicad_sch)
                            fix: a tighter crystal, or a TCXO where the radio takes one
                            input in1:24e84980e98a3b9a
```

<!-- berc:generated-end -->

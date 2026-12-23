# BOM checks

The `BOM` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **E series** · Wikipedia, *E series of preferred numbers* (E6 to E192, how the steps are built); the standard is IEC 60063, *Preferred number series for resistors and capacitors*, by title. [en.wikipedia.org/wiki/E_series_of_preferred_numbers](https://en.wikipedia.org/wiki/E_series_of_preferred_numbers)
- **Yageo RC_L** · Yageo, *General purpose chip resistors RC_L series*, product specification V.11 (May 2020), "Ordering information - global part number" (an MPN that encodes size, tolerance and value; fetched through a headless browser, Mouser refuses plain HTTP clients). [mouser.com PYu_RC_Group_51_RoHS_L_11](https://www.mouser.com/datasheet/2/447/PYu_RC_Group_51_RoHS_L_11-1984063.pdf)
- **EPCI DC bias** · T. Zednicek, EPCI, *High CV MLCC DC/AC bias ageing capacitance loss explained* (2019). [epci.eu](https://epci.eu/wp-content/uploads/2019/10/HIGH-CV-MLCC-DCAC-BIAS-AGEING-CAPACITANCE-LOSS-EXPLAINED.pdf)
- **KiCad variants** · KiCad, *Schematic Editor* 10.0 documentation, "Design variants" and the Symbol Fields Table. [docs.kicad.org/10.0/en/eeschema/eeschema.html](https://docs.kicad.org/10.0/en/eeschema/eeschema.html)
- **SNVA112A** · TI, *AN-1378 Method for Calculating Output Voltage Tolerances in Adjustable Regulators* (2013). [ti.com/lit/an/snva112a](https://www.ti.com/lit/an/snva112a/snva112a.pdf)
- **SLVAFE6** · TI, *Adjusting the Output Voltage of a Fixed Output Voltage DC-DC Converter* (2022). [ti.com/lit/an/slvafe6](https://www.ti.com/lit/an/slvafe6/slvafe6.pdf)
- **JESD48** · JEDEC, *Product Discontinuance*, by title (how vendors announce end of life).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`BOM-1` Resistors (or capacitors) with values a step apart that could be one value](bom-1.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-2` Capacitor voltage, size and dielectric report: find odd ones](bom-2.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-3` Big and small connectors, big and small parts, SMT and THT mixed and similar](bom-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-4` Propose consolidating identical resistors into resistor networks](bom-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-5` No TODOs or "calculate later" values left ≈ BOM-6](bom-5.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-6` "Calculate later" part mounted](bom-6.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-7` Depopulate spare and debug parts for release](bom-7.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`BOM-8` LED swapped (polarity)](bom-8.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-9` Part without a value](bom-9.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-10` Value that doesn't parse or isn't a standard series value](bom-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-11` Same value in two packages](bom-11.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`BOM-12` Value field vs the MPN's parameters: resistance, capacitance, voltage, tolerance or package decoded from the part number disagree with the value or footprint (13k3 for 3k3)](bom-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-13` Variant: a part's DNP flag disagrees with its per-variant fields, or a variant BOM is built from the base DNP flags](bom-13.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-14` Mounted part without an MPN](bom-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-15` MPN not recommended for new designs, obsolete or single-source (DPO2036)](bom-15.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-16` Tolerance missing or loose on a part in a precision role (regulator feedback, ADC reference divider, sense gain)](bom-16.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-17` One MPN with two different values (a copy-paste part)](bom-17.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`BOM-18` Parts of the vendor's typical application or reference design left out without a stated reason](bom-18.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`BOM-19` Odd one out within a circuit block (a regulator with its passives, an amplifier stage, a filter, a divider, a small sheet): one part of a different case size (0201 beside 1206), mount type, series, dielectric or tolerance grade than its siblings of the same role, connectors excluded, with the likely reason (oversight, leftover of a copied design, lost cost, weak link) ≈ BOM-3 (board-wide), PAS-40, PAS-41, ANA-24, ANA-25](bom-19.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`BOM-20` MPN on the board but not in the parts snapshot (`parts.lock.toml`): its facts and footprint reviews go unchecked](bom-20.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-21` MPN whose maker is not settled: several parts in the part source and no `MfgN` beside it (the makers named), or an `MfgN` the source knows no part of that MPN by, or does not know at all (SN74LVC1G17DCKR by TI and UMW, maker-less stubs)](bom-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-22` Maker field (`MfgN`) filled without the MPN field it belongs beside (`MpnN`)](bom-22.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`BOM-23` Order codes of one part (`Mpn1`, `Mpn2`) that are not the same part: another output or zener voltage, gain, load capacitance, stand-off voltage or number of leads](bom-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |

<!-- berc:checks-end -->

# PIN checks

The `PIN` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **SLVA139** · TI, *Reverse Current/Battery Protection Circuits* (2003): series diode, low-side NMOS and high-side PMOS. [ti.com/lit/an/slva139](https://www.ti.com/lit/an/slva139/slva139.pdf)
- **SLVAE57** · TI, *Basics of Ideal Diodes*, rev. B (2021): Schottky vs PMOS vs ideal-diode controllers for reverse battery protection and ORing. [ti.com/lit/an/slvae57](https://www.ti.com/lit/an/slvae57/slvae57.pdf)
- **SLVA862A** · TI, *Basics of eFuses* (2016, rev. 2018): fuses, PTCs and eFuses compared; inrush, overcurrent, overvoltage and reverse polarity protection. [ti.com/lit/an/slva862a](https://www.ti.com/lit/an/slva862a/slva862a.pdf)
- **LM74700-Q1** · TI, *Low IQ Reverse Battery Protection Ideal Diode Controller* datasheet, SNOSD17G (2020): TVS selection and ORing. [ti.com/lit/ds/symlink/lm74700-q1](https://www.ti.com/lit/ds/symlink/lm74700-q1.pdf)
- **Fuseology** · Littelfuse, *Fuseology Selection Guide: Fuse Characteristics, Terms and Consideration Factors* (fetched 21 Oct 2026 through a headless browser, littelfuse.com refuses plain HTTP clients): the eleven "Selection Factors", derating, I²t, and the PTC terms. [littelfuse.com](https://www.littelfuse.com/~/media/electronics/product_catalogs/littelfuse_fuseology_selection_guide.pdf.pdf)
- **SMF** · Littelfuse, *TVS Diodes SMF Series, Surface Mount 200 W* datasheet (fetched through a headless browser): the standoff, breakdown and clamping table quoted below. [littelfuse.com](https://www.littelfuse.com/assetdocs/tvs-diodes-smf-datasheet?assetguid=7eb8a5b6-bdd0-4561-8f19-0c3cc6f9b2af)
- **AN88** · Linear Technology (now ADI), Application Note 88, *Ceramic Input Capacitors Can Cause Overvoltage Transients* (2001) (fetched through a headless browser). [analog.com](https://www.analog.com/media/en/technical-documentation/application-notes/an88f.pdf)
- **SNVA538** · National Semiconductor (TI), *Input Filter Design for Switching Power Supplies*. [ti.com/lit/an/snva538](https://www.ti.com/lit/an/snva538/snva538.pdf)
- **SLVA769A** · TI, *Understanding Undervoltage Lockout in Power Devices* (2016, rev. 2018). [ti.com/lit/an/slva769](https://www.ti.com/lit/an/slva769/slva769.pdf)
- **Wikipedia** · readable overviews: [Transient-voltage-suppression diode](https://en.wikipedia.org/wiki/Transient-voltage-suppression_diode), [Resettable fuse](https://en.wikipedia.org/wiki/Resettable_fuse), [Fuse (electrical)](https://en.wikipedia.org/wiki/Fuse_%28electrical%29), [USB hardware](https://en.wikipedia.org/wiki/USB_hardware) ("Voltage tolerance and limits": VBUS up to 5.5 V since USB Type-C).
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`PIN-1` No reverse polarity protection on a power input](pin-1.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-2` Fast blow fuse where inrush is expected (bulk capacitance, motors, hot-plug): nuisance trips](pin-2.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-3` Power outputs on connectors from nets used on board: suggest an eFuse or switch with short and overload protection](pin-3.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`PIN-4` No overcurrent protection (fuse, polyfuse, eFuse) on a power input](pin-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`PIN-5` No overvoltage protection (TVS, clamp, OVP switch) on a power input](pin-5.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-6` No input filter (bulk capacitor, ferrite or LC) on a power input](pin-6.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`PIN-7` Fuse rating vs the expected current: holds the worst-case normal load, blows on the fault it is there for](pin-7.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-8` TVS standoff voltage below the input's operating maximum: it conducts in normal operation and burns](pin-8.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`PIN-9` TVS clamping voltage above the absolute maximum of what it protects (the regulator or part behind it)](pin-9.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-10` Polyfuse hold current below the load, or its resistance in series with a supply that needs to be accurate](pin-10.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-11` Fuse or polyfuse rated above the connector, cable or trace it protects](pin-11.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-12` Two power sources on one net (battery and USB, two inputs, two connectors) without ORing diodes, an ideal-diode controller or a switch](pin-12.md) | error | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-13` Reverse protection by a series diode on an input over about 1 A: suggest a PMOS ideal diode (dissipation, dropout)](pin-13.md) | suggestion | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-14` No bulk capacitance where a supply arrives through a long cable or is hot-plugged: inductive overshoot on connection can exceed ratings](pin-14.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-15` Fuse voltage rating below the supply voltage (32 V DC fuses on a 48 V input)](pin-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`PIN-16` No undervoltage lockout on a power input whose source can sag (battery, long cable): regulators restart in a loop and loads see a brown-out](pin-16.md) | warning | <span class="berc-dot berc-planned">○</span> planned |
| [`PIN-17` PMOS reverse-polarity switch with \|Vin\| above its Vgs(max) and no gate zener or divider, or a standard-threshold FET on an input of 5 V or less that never turns fully on ≈ DRV-10](pin-17.md) | error | <span class="berc-dot berc-planned">○</span> planned |

<!-- berc:checks-end -->

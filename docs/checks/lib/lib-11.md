# `LIB-11` Pin to pad mapping wrong on a polarized part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, NET-7 |

**Missing:** LEDs, transistors, polarized capacitors, Zeners in three-lead packages, diodes with more than two pins.

**Data it needs:** graph, part classes, pin roles. **Folds in:** [`BOM-8`](../bom/bom-8.md).

<!-- berc:facts-end -->

**Looks at.** Fitted diodes with one anode and one cathode pin. With a board file: the pad numbers of the placed footprint and the cathode bar on its silkscreen. The package that the footprint's name states. LEDs and bidirectional TVS diodes are left out.

**What it catches.** A diode whose symbol has its anode on the pad at the footprint's cathode bar, one finding per footprint over all its parts. And a Schottky or rectifier diode with cathode 1 and anode 2 in a three-lead package (SOT-23, SOT-23-3, SOT-323), where no diode is connected that way.

**Why it matters.** The layout matches the schematic, so ERC and DRC pass, yet the part is mounted reversed by design, or the symbol's pin names are swapped and mislead every review that reads them. A reversed TVS or Schottky conducts at power-up. It happens most where pin numbering differs between packages of the same function: diode symbols number cathode 1 in KiCad, but SOT-23 diodes put the cathode or the common pin on pin 3.

**Example.** A BAT54 Schottky in SOT-23 (pin 1 anode, pin 3 cathode) drawn with KiCad's two-pin diode symbol, whose pin 1 is the cathode, on a three-pad SOT-23 footprint: pad 1 gets the cathode net and pad 2 (not connected inside the part) the anode. The diode is out of circuit; in a reverse-polarity protection the board is unprotected. LED orientation at assembly is a related question (`BOM-8`).

**How to check.** Take the silkscreen's reach past each of the two pads. The bar is at the pad where it reaches further by at least `bar_offset` (0.5 mm, a chosen value); a symmetric silkscreen says nothing, unless lines cross the body in one half only, as on an axial diode. A circle or arc round a pad is the outline of a diode that stands upright on it, and does not count. That pad must be the symbol's cathode. In a three-lead package, a single diode uses pad 3, and two in series have the anode on pad 1 and the cathode on pad 2, so cathode 1 with anode 2 is wrong. A Zener is not judged by its package: a shunt reference drawn as one may have that pinout.

**Fix.** Use a symbol whose pin numbering matches the package (a three-pin diode symbol for SOT-23 diodes), or a footprint with the matching pad numbering; keep the pairing in the library part so it is chosen once.

**References.** Diodes Inc., BAT54 datasheet DS11005 Rev. 34-2, page 1 (SOT23 pinout diagram) ([diodes.com](https://www.diodes.com/assets/Datasheets/ds11005.pdf)); Nexperia, BAT54, BAT54A, BAT54C, BAT54S and BAV99 datasheets, table 2 (pinning information); KLC S2.3 (a separate symbol per footprint option), S4.1; KiCad ERC "Assigned footprint doesn't match footprint filters" (catches some mismatches).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-11"]`, or for one run with `--set LIB-11.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `LIB-11.bar_offset` | 0.5 mm | how much further the silkscreen of a diode's footprint reaches past one pad than past the other to count as its cathode bar, or a bar across the body lies from its middle |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-11` reports on it.

### `lib-11_diode_polarity`

<div class="berc-sheet" markdown>
![The test schematic lib-11_diode_polarity](../../assets/schematics/lib-11_diode_polarity.svg#only-light){ width="1401" }
![The test schematic lib-11_diode_polarity](../../assets/schematics/lib-11_diode_polarity-dark.svg#only-dark){ width="1401" }
</div>

```text
  error      LIB-11 #8ez    D12 on footprint Fixture:D_Axial_Bar2: the cathode bar on the silkscreen is at pad 2, which is the anode in the symbol
                            part D12
                            cathode bar = pad 2 (pcb lib-11_diode_polarity.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:6302c58c675e5282
  error      LIB-11 #21t    D2 and D3 on footprint Fixture:D_SOD-523: the cathode bar on the silkscreen is at pad 1, which is the anode in the symbol
                            part D2, part D3
                            cathode bar = pad 1 (pcb lib-11_diode_polarity.kicad_pcb)
                            fix: compare the symbol's pin names and drawing with the datasheet: give the cathode the number of the pad at the bar, then check the nets on both pins
                            input in1:c6fcd854763c81d5
  error      LIB-11 #zcn    D7 is a diode in a three-lead package with its cathode on pad 1, its anode on pad 2 and nothing on pad 3: no diode of such a package is connected that way
                            part D7
                            related: pin D7.1, pin D7.2
                            fix: use a three-pin symbol with the pinout of the part's datasheet
                            input in1:55480b23c52c62a9
  error      LIB-11 #epr    D9 is a diode in a three-lead package with its cathode on pad 1, its anode on pad 2 and nothing on pad 3: no diode of such a package is connected that way
                            part D9
                            related: pin D9.1, pin D9.2
                            fix: use a three-pin symbol with the pinout of the part's datasheet
                            input in1:8f61d7a2cd72c3ea
```

<!-- berc:generated-end -->

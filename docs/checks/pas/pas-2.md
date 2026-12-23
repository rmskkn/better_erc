# `PAS-2` Capacitor leakage on a current-set or reference pin

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-5, CFG-7, RPT-26 |

**Missing:** LT3042, LT3094; generic SET pins without part data.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data, passive technology.

<!-- berc:facts-end -->

**Looks at.** The current that a pin drives into its own network and its error (`source_current` of the part data), the resistor there, the project's highest ambient temperature, and the leakage or insulation resistance that the capacitor's maker specifies.

**What it catches.** A capacitor on a pin that sets a voltage through a precision current (the SET pin of the LT3045, LT3042, LT3094 and LT3080, a reference's filter pin, a current-programmed reference node) whose leakage, at the pin's voltage and the hottest ambient, is a noticeable fraction of that current. Electrolytic, polymer and tantalum parts specify leakage in microamps; ceramics and film in nanoamps or less.

**Why it matters.** On these regulators the output is `Vout = ISET × RSET` with ISET 100 µA (LT3045, LT3042, LT3094) or 10 µA (LT3080). Any current that leaks out of the SET node is subtracted: the LT3045 datasheet says "Capacitor leakage of even 100nA is a 0.1% DC error. Therefore, LTC recommends the use of a good quality low leakage ceramic capacitor"; the LT3080's 10 µA makes 10 nA a 0.1 % error. At datasheet maxima a 4.7 µF 6.3 V polymer tantalum may leak 0.1·C·V ≈ 3 µA (3 % low), a wet aluminium part 3 µA or more, an MnO2 tantalum 0.5 µA (0.5 %), while an X7R MLCC's insulation resistance (≥ 500 MΩ·µF) keeps it near 30 nA at 3.3 V. Leakage of electrolytics and tantalums rises several times at 85 °C and above and is highest after storage. The datasheets do not attribute oscillation to this leakage: the loop tolerates the SET capacitor's high ESR and ESL, and the erratic behaviour they describe comes from an unbypassed SET node.

**Example.** An LT3045 at 3.3 V (RSET 33.2 kΩ) with a 4.7 µF polymer tantalum on SET for lower noise in a vibrating enclosure: correct about piezo noise (`PAS-8`), but at the polymer's specified leakage the output can sit tens of millivolts low, more when hot.

**How to check.** The voltage of the pin is its current times the resistance from it to ground. The leakage there comes from the maker's figure: a share of C·V with a floor, a current at the rated voltage, or an insulation resistance. It is taken at `ambient` of `[intent]`, with the factor that the maker gives for a hot part, or at 25 °C if the project states no ambient.

The capacitors of the pin together may leak `passive_share` (25 %) of the error of the pin's current: 0.5 % on an LT3045, whose current is 98 to 102 µA over temperature. If the datasheet itself gives a highest leakage, that counts instead. Several parts on one net add their currents.

The check is quiet if the part data gives no current for the pin, if an output or a connector drives the pin, and on a capacitor without a leakage figure. It also passes a capacitor of the technology that the datasheet names for the pin: the least insulation resistance of a large ceramic capacitor is far below what the part has.

The default of `passive_share` is a chosen value: no source states it.

**Fix.** A low-leakage ceramic (class 1 where the value allows, else X7R) or a film capacitor; where vibration rules out ceramics, film, or a tantalum whose specified leakage fits the budget. Guard ring and clean board as the datasheet describes.

**References.** LT3045 p. 15 to 16 (leakage paths, guard ring, 100 nA = 0.1 %), p. 18 (piezo, tantalum/electrolytic/film allowed), p. 19 (bypass capacitor leakage, low-leakage ceramic); LT3042 and LT3094, the same sections; LT3080, "Ten nanoamperes of leakage into or out of the SET pin ... creates a 0.1% error"; KEM-POLY (DCL ≤ 0.1·C·V); KEM-X7R (insulation resistance).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-2"]`, or for one run with `--set PAS-2.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-2.passive_share` | 0.25 | the share of the error of the pin's own current that a capacitor's leakage may add |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-2` reports on it.

### `pas-2_set_pin_leakage`

<div class="berc-sheet" markdown>
![The test schematic pas-2_set_pin_leakage](../../assets/schematics/pas-2_set_pin_leakage.svg#only-light){ width="2688" }
![The test schematic pas-2_set_pin_leakage](../../assets/schematics/pas-2_set_pin_leakage-dark.svg#only-dark){ width="2688" }
</div>

```text
  warning    PAS-2 #m9g     C1 at U1.7 (SET) may leak 15.6 µA at 3.32 V and 85 °C: 15.6 % of the 100 µA that set the voltage there, so it falls by as much. No more than 500 nA is left beside the error of that current (estimate)
                            part C1, pin U1.7
                            C1 leakage (Mpn1) = 15.6 µA, 0.1·C·V for 4.7 µF at 3.32 V, 10.0 times that at 85 °C (datasheet KEMET data sheet: KO-CAP T52X/T530 polymer electrolytic capacitors, T2076 (3 Dec 2026), p. 3-6, the part number and temperature stability)
                            hottest ambient = 85 °C (project pas-2_set_pin_leakage.berc.toml intent.ambient)
                            U1 pin current = 100 µA (datasheet LT3045 p. 3, SET pin current over temperature)
                            allowed leakage = 500 nA (assumed PAS-2.passive_share)
                            fix: a ceramic (class 1 where the value allows, else X7R) or a film capacitor; where the board vibrates, a film capacitor or a tantalum one whose specified leakage fits
                            input in1:0761864ccd483ae2
  warning    PAS-2 #mts7    C3 at U3.4 (SET) may leak 5 µA at 3.32 V and 85 °C: 50.0 % of the 10 µA that set the voltage there, so it falls by as much. No more than 50 nA is left beside the error of that current (estimate)
                            part C3, pin U3.4
                            C3 leakage (Mpn1) = 5 µA, the maker's lowest limit, 500 nA, 10.0 times that at 85 °C (datasheet KEMET data sheet: Tantalum surface mount capacitors, standard tantalum, T491 industrial grade MnO2, T2005 (8 Jul 2026), p. 2-3, the lowest limit from the ratings table)
                            hottest ambient = 85 °C (project pas-2_set_pin_leakage.berc.toml intent.ambient)
                            U3 pin current = 10 µA (datasheet LT3080 p. 4, SET pin current over temperature)
                            allowed leakage = 50 nA (assumed PAS-2.passive_share)
                            fix: a ceramic (class 1 where the value allows, else X7R) or a film capacitor; where the board vibrates, a film capacitor or a tantalum one whose specified leakage fits
                            input in1:b573b935fd16436f
```

<!-- berc:generated-end -->

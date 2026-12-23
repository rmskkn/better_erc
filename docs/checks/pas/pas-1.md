# `PAS-1` Passive on a pin does not meet the selection its datasheet states

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-6, NET-23 |

**Missing:** inductors; most part entries state no selection yet.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, part data, passive technology. **Folds in:** [`DEC-5`](../dec/dec-5.md), [`RAIL-8`](../rail/rail-8.md).

<!-- berc:facts-end -->

**Looks at.** The kind of part that the part data asks for at a pin (`[[part.required.select]]`), and what the order codes, part files and fields say of the capacitor or resistor fitted there.

**What it catches.** A capacitor, resistor or inductor on a pin whose datasheet asks for a kind of part (a technology, a dielectric, an ESR window, a tolerance, a TCR, a termination), when the part fitted does not meet it and no more specific PAS, RATE, RAIL or DEC check covers that parameter.

**Why it matters.** Datasheets say these things in prose ("use X5R or X7R", "a low-ESR ceramic", "ESR between 0.1 and 1 Ω", "a 1 % resistor") and a schematic review reads them once, if at all. A part that meets the value but not the kind passes every value check and fails on the bench or in the field.

**Example.** An ADP7118 with a 2.2 µF Y5V output capacitor: the value is right, and the datasheet says that Y5V and Z5U capacitors are not recommended for use with any LDO. Or a converter's bootstrap capacitor in Y5V, where the datasheet asks for X7R or X5R.

**How to check.** For each requirement of each part that states a kind, find the capacitors or resistors fitted between the pin and the place it names, and compare what is known of them with each selection. A pin is reported when every part there is known to be of another kind: one capacitor of the right kind beside others is enough. With several order codes each has to meet the selection, and the finding names the one that does not. A part of which nothing is known is not judged.

A parameter with a check of its own is reported there: leakage under `PAS-2` and `PAS-3`, a temperature coefficient under `PAS-22`, the ESR at a regulator's output under `RAIL-8`, and what holds only for a board with a stated environment under `PAS-8`. The finding quotes the sentence and the page of the datasheet. It is a suggestion where the datasheet only recommends the kind.

**Fix.** Fit a part of the kind the datasheet asks for, or waive with the reason the datasheet's condition does not apply.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-1` reports on it.

### `pas-1_datasheet_kind`

<div class="berc-sheet" markdown>
![The test schematic pas-1_datasheet_kind](../../assets/schematics/pas-1_datasheet_kind.svg#only-light){ width="2750" }
![The test schematic pas-1_datasheet_kind](../../assets/schematics/pas-1_datasheet_kind-dark.svg#only-dark){ width="2750" }
</div>

```text
  warning    PAS-1 #g56     C1 at U1.1 (VOUT): Y5V, where the pin takes dielectric not class 3; the datasheet says "Y5V and Z5U capacitors are not recommended for use with any LDO" (ADP7118 table 2 p. 4)
                            part C1, pin U1.1
                            required at VOUT = a capacitor of at least 2.2 µF to ground (ADP7118 table 5 p. 6) (partdb builtin:adi/adp7118.toml ADP7118)
                            C1 dielectric = Y5V (sch pas-1_datasheet_kind.kicad_sch)
                            fix: a part with dielectric not class 3, or a waiver that says why the datasheet's condition does not hold here
                            input in1:661a4910e856a554
  warning    PAS-1 #vz4     C5 at U4.1 (BOOT): Y5V, where the pin takes dielectric class 1 or class 2; the datasheet says "must be a high-quality ceramic type with an X7R or X5R grade dielectric for temperature stability" (SNVSAZ1A p. 20, bootstrap capacitor selection)
                            part C5, pin U4.1
                            required at BOOT = a capacitor of 100 nF to SW (SNVSAZ1A p. 3) (partdb builtin:ti/lv14360.toml LV14360)
                            C5 dielectric = Y5V (sch pas-1_datasheet_kind.kicad_sch)
                            fix: a part with dielectric class 1 or class 2, or a waiver that says why the datasheet's condition does not hold here
                            input in1:4a5f9fffecf0c80d
  warning    PAS-1 #ht8     C7 at U6.1 (BOOT): Y5V, where the pin takes dielectric class 1 or class 2; the datasheet says "must be a high-quality ceramic type with an X7R or X5R grade dielectric for temperature stability" (SNVSAZ1A p. 20, bootstrap capacitor selection)
                            part C7, pin U6.1
                            required at BOOT = a capacitor of 100 nF to SW (SNVSAZ1A p. 3) (partdb builtin:ti/lv14360.toml LV14360)
                            C7 dielectric (Mpn2) = Y5V (datasheet Murata, Chip Monolithic Ceramic Capacitors catalog (Cat.No.C02E-16), Part Numbering, p. 2-5)
                            fix: a part with dielectric class 1 or class 2, or a waiver that says why the datasheet's condition does not hold here
                            input in1:56a6291bc397bbce
```

<!-- berc:generated-end -->

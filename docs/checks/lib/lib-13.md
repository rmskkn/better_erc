# `LIB-13` Units of one part disagree

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on TOOL-3, IMP-1 |

**Data it needs:** graph, fitted parts, drawing geometry.

<!-- berc:facts-end -->

**Looks at.** The schematic drawing: the Value and Footprint fields of each placed unit, and what the pins that units share are drawn on.

**What it catches.** A multi-unit part (a quad op-amp, a hex inverter, a dual MOSFET) whose units carry different footprints or values, or whose shared power pins are connected to different nets in different units.

**Why it matters.** The units are one physical part. If unit A says `TLV9064` and unit C says `TLV9062`, the BOM gets one of them and half the schematic was designed for the other; if the footprint differs, the netlist exporter picks one and the other unit's assumption is silently lost. Shared power pins on two nets short the nets through the part (or, with hidden pins, connect two rails by name).

**Example.** A 74HC14 drawn with its power on every unit by hidden pins: units A to E on `+3V3`, unit F copied from another sheet where the hidden pin's net was `+5V`. The netlist joins `+3V3` and `+5V` through the part's VCC pin.

**How to check.** For each fitted part of a multi-unit symbol, the Value and Footprint text of its placed units are compared; a unit that leaves a field empty states nothing. A pin number drawn in several units has one net per drawing, read from the label, sheet pin, power symbol or other part's pin it is tied to on its sheet, or from its name for a hidden power input. Two different nets are a finding. A shared pin whose net the drawing does not tell this way, such as one left open in a second unit, is not reported. KiCad's own ERC checks all three ("Units of same symbol have different values", "Different footprint assigned in another unit of the symbol", "Different net assigned to a shared pin in another unit of the symbol"). A netlist has no fields per unit, so the check does not run on one.

**Fix.** Set fields on the symbol, not per unit; draw shared power pins in a separate power unit (KLC S3.8) instead of hiding them in each unit.

**References.** KiCad ERC "Conflicts ERC checks"; KLC S3.8 (multi unit symbols), S4.6 (hidden pins).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-13` reports on it.

### `lib-13_units_disagree`

<div class="berc-sheet" markdown>
![The test schematic lib-13_units_disagree](../../assets/schematics/lib-13_units_disagree.svg#only-light){ width="1374" }
![The test schematic lib-13_units_disagree](../../assets/schematics/lib-13_units_disagree-dark.svg#only-dark){ width="1374" }
</div>

```text
  warning    LIB-13 #vjb    U1: the units of one part disagree: Value TLV9062 (unit A, C), TLV9064 (unit B)
                            part U1
                            unit A Value = TLV9062 (sch lib-13_units_disagree.kicad_sch)
                            unit B Value = TLV9064 (sch lib-13_units_disagree.kicad_sch)
                            unit C Value = TLV9062 (sch lib-13_units_disagree.kicad_sch)
                            fix: set the same value and footprint on every unit (Edit Symbol Fields does all of them at once)
  warning    LIB-13 #nkv    U2: the units of one part disagree: Footprint Package_SO:SOIC-8_3.9x4.9mm_P1.27mm (unit A, B), Package_SO:TSSOP-8_4.4x3mm_P0.65mm (unit C)
                            part U2
                            unit A Footprint = Package_SO:SOIC-8_3.9x4.9mm_P1.27mm (sch lib-13_units_disagree.kicad_sch)
                            unit B Footprint = Package_SO:SOIC-8_3.9x4.9mm_P1.27mm (sch lib-13_units_disagree.kicad_sch)
                            unit C Footprint = Package_SO:TSSOP-8_4.4x3mm_P0.65mm (sch lib-13_units_disagree.kicad_sch)
                            fix: set the same value and footprint on every unit (Edit Symbol Fields does all of them at once)
```

<!-- berc:generated-end -->

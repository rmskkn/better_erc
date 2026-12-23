# `PAS-11` Class 3 dielectric (Y5V, Z5U) where capacitance matters

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-24, CFG-7 |

**Missing:** series without a decoded dielectric.

**Data it needs:** graph, part classes, values, passive roles, passive technology. **Folds in:** [`RATE-16`](../rate/rate-16.md).

<!-- berc:facts-end -->

**Looks at.** The dielectric of each order code of the capacitor, its role, and the least capacitance that the [part data](../../part-database.md) of the part it serves asks for.

**What it catches.** Y5V, Z5U and similar class 3 capacitors anywhere their capacitance is relied on: decoupling a part with a minimum, a regulator's input or output, a filter, a timer.

**Why it matters.** Y5V is specified +22/−82 % over −30 to 85 °C, loses most of its capacitance at a DC bias, and ages several percent per decade-hour: a 10 µF part can be 2 µF at temperature and bias. It is cheap and almost never the right choice on a modern board.

**Example.** A 10 µF Y5V on an LDO's output that needs at least 1 µF: fine on the bench at room temperature, unstable in the cold.

**How to check.** The check reports the class 3 capacitors whose role is known and is more than `Bulk`, one finding for each value and dielectric. It raises the finding to a warning where a minimum capacitance applies: a regulator's output or input, or a pin with a required capacitor. The capacitors that `PAS-1` reports for their dielectric, and the places that `PAS-6`, `PAS-7`, `PAS-8`, `PAS-10`, `PAS-12` and `CLK-2` judge, are left to them.

**Fix.** X5R or X7R of a higher rated voltage or larger case.

**References.** ADI-CER (a 4.7 µF Y5V 0603 at 5 V is 0.33 µF); MUR-VOLT; MUR-GRM.

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-11` reports on it.

### `pas-11_class_3_capacitors`

<div class="berc-sheet" markdown>
![The test schematic pas-11_class_3_capacitors](../../assets/schematics/pas-11_class_3_capacitors.svg#only-light){ width="1206" }
![The test schematic pas-11_class_3_capacitors](../../assets/schematics/pas-11_class_3_capacitors-dark.svg#only-dark){ width="1206" }
</div>

```text
  warning    PAS-11 #gy1    C1 (Y5V ceramic) loses more than half of the capacitance over temperature, and more with voltage and age; U1 needs at least 1 µF where C1 is
                            part C1
                            related: part U1
                            C1 = Y5V ceramic (sch pas-11_class_3_capacitors.kicad_sch)
                            U1 least capacitance = 1 µF (SBVS320D table 5.3 p. 4) (partdb builtin:ti/tlv755p.toml TLV755P)
                            fix: an X5R or X7R ceramic, of a higher rated voltage or a larger case if the value needs it
                            input in1:0a25fc63420b1492
  suggestion PAS-11 #2hd    C3 and C4 (Z5U ceramic) lose more than half of the capacitance over temperature, and more with voltage and age
                            part C3, part C4
                            C3 = Z5U ceramic (sch pas-11_class_3_capacitors.kicad_sch)
                            C4 = Z5U ceramic (sch pas-11_class_3_capacitors.kicad_sch)
                            fix: an X5R or X7R ceramic, of a higher rated voltage or a larger case if the value needs it
                            input in1:d45365d8ade85ac1
```

PAS-11 also fires on the test schematics of other checks: `pas-1_datasheet_kind`, `rate-8_temperature_ranges`.

<!-- berc:generated-end -->

# `RAIL-23` Regulator symbol shared by siblings with different VFB or Vout

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-7, RPT-6 |

**Missing:** siblings that differ in pinout or frequency.

**Data it needs:** graph, part classes, values, rails, pin roles. **Folds in:** [`RAIL-2`](rail-2.md).

<!-- berc:facts-end -->

**Looks at.** Every part number of a regulator (`Mpn1`, `Mpn2`, ...) and its value. For each, the fixed output voltage or the feedback reference, from the part database or from the digits of the number (`TLV70233`, `AP2112K-3.3`). The feedback divider and the voltage of the rail show what each choice would make.

**What it catches.** A regulator whose part numbers, or whose value and part number, set different voltages: fixed outputs of 1.8 V and 3.3 V, references of 0.6 V and 0.8 V, or a fixed and an adjustable part. The divider or the net was then computed for one of them only. Differences up to `options_apart_max` (2 %) pass. A part number that neither the database nor its digits explain is not judged, nor is a regulator without a part number or with several outputs.

**Why it matters.** Vendors sell families on one datasheet: 0.6 V and 0.8 V reference options, 1.8 V and 3.3 V fixed outputs, pins that are PG on one option and NC on another. The symbol says "RT5760" or "TLV702", the divider matches one sibling, and the BOM orders another.

**Example.** The AP64060 (VFB 800 mV, 2 MHz) and AP64062 (810 mV, 1.2 MHz) share a datasheet. The RT5760A/B have PG on pin 6, the RT5760C/D have it NC, so a BOM line that allows A, C and D mixes two pinouts. A 3.3 V LDO on a 1.8 V net (`RAIL-4`) is the same story with fixed outputs.

**How to check.** For each part number of the BOM line, find its reference or fixed output, compute the output with the divider on the board, and compare the results with each other and with the rail. Compare the pinouts and switching frequencies in the ordering information by hand. The limits of 2 % (`options_apart_max`) and 5 % (`voltage_tolerance`) are chosen values.

**Fix.** Pin the BOM to the options that match, and put the deciding letter in the symbol's value.

**References.** AP64060 Electrical Characteristics (VFB per part); RT5760 Ordering Information and pin description; TLV702 §11.1.2.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."RAIL-23"]`, or for one run with `--set RAIL-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `RAIL-23.options_apart_max` | 0.02 | how far the outputs or references of a regulator's part numbers may be apart, as a fraction of the higher |
| `RAIL-23.voltage_tolerance` | 0.05 | how far an output may be from the voltage of its rail, as a fraction of it |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RAIL-23` reports on it.

### `rail-23_sibling_voltages`

<div class="berc-sheet" markdown>
![The test schematic rail-23_sibling_voltages](../../assets/schematics/rail-23_sibling_voltages.svg#only-light){ width="2390" }
![The test schematic rail-23_sibling_voltages](../../assets/schematics/rail-23_sibling_voltages-dark.svg#only-dark){ width="2390" }
</div>

```text
  warning    RAIL-23 #bpa   the parts named for U1 set different voltages: Mpn1 TLV70218DBVR has a fixed 1.8 V and Value TLV70233 has a fixed 3.3 V; +1V8 is meant to have 1.8 V
                            part U1
                            related: net +1V8
                            U1 Mpn1 TLV70218DBVR = 1.8 V (partdb builtin:ti/tlv702.toml TLV702)
                            U1 Value TLV70233 = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            +1V8 voltage = 1.8 V (derived voltage from the net name)
                            fix: change Value, which does not fit +1V8
                            input in1:9cb6c90311b5d01a
  warning    RAIL-23 #5dmt  the parts named for U3 set different voltages: Mpn1 AP64060WU-7 has a reference of 800 mV, so 3.327 V and Mpn2 RT5760AHGH6F has a reference of 600 mV, so 2.495 V; its divider is R1 and R2; +3V3_A is meant to have 3.3 V
                            part U3
                            related: net +3V3_A, part R1, part R2
                            U3 Mpn1 AP64060WU-7 = 800 mV (partdb builtin:diodes/ap64060.toml AP64060)
                            U3 Mpn2 RT5760AHGH6F = 600 mV (partdb builtin:richtek/rt5760.toml RT5760)
                            +3V3_A voltage = 3.3 V (derived voltage from the net name)
                            fix: change Mpn2, which does not fit +3V3_A
                            input in1:6b660e5ab89d13b6
  warning    RAIL-23 #5de   the parts named for U5 set different voltages: Mpn1 TLV70225DBVR has a fixed 2.5 V and Mpn2 TLV70228DBVR has a fixed 2.8 V; +2V5 is meant to have 2.5 V
                            part U5
                            related: net +2V5
                            U5 Mpn1 TLV70225DBVR = 2.5 V (partdb builtin:ti/tlv702.toml TLV702)
                            U5 Mpn2 TLV70228DBVR = 2.8 V (partdb builtin:ti/tlv702.toml TLV702)
                            +2V5 voltage = 2.5 V (derived voltage from the net name)
                            fix: change Mpn2, which does not fit +2V5
                            input in1:d9e60460c19349c9
```

RAIL-23 also fires on the test schematics of other checks: `bom-23_order_codes_differ`, `rail-3_wrong_voltage_names`.

<!-- berc:generated-end -->

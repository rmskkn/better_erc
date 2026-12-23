# `BOM-23` Order codes of one part that are not the same part

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5, CFG-9 |

**Missing:** the pinout; another package with as many leads; differing port counts.

**Data it needs:** graph, part data.

<!-- berc:facts-end -->

**Looks at.** The MPN fields of each fitted part that names two or more order codes (`Mpn1`, `Mpn2`), the part data of each code, and its package in the parts snapshot (`parts.lock.toml`, key `case`).

**What it catches.** Order codes of one part that cannot replace each other: a different fixed output voltage, gain, zener voltage, crystal load capacitance, or stand-off voltage, or a different number of leads.

**Why it matters.** Whoever buys the parts takes any of the listed codes. When one of them is another part, some boards of a batch carry a wrong supply voltage or a wrong gain, or the part does not fit its footprint. The schematic shows one value and one symbol, so nobody sees the difference before assembly.

**Example.** A regulator lists `TLV70233DBVR` and, as an alternative, `TLV70218DBVR`. The first makes 3.3 V and the second 1.8 V.

**How to check.** better_erc (`erc_checks/src/bom/bom_23.rs`) looks up each order code on its own in the [part database](../../part-database.md) and compares the typical values. Two of them may differ by `difference` (5 %), two stand-off voltages by `standoff_difference` (25 %), because makers grade TVS diodes in different steps. Both limits are chosen values. The number of leads is read from the distributor's package name (`SOT-23-6`, `16-VFQFN Exposed Pad`, `SOIC-8`). Ratings such as voltage, current, and on-resistance are not compared here: they differ between good second sources. There is one finding for all parts with the same codes. A code that the data does not know is not compared.

The pinout is not compared, because the part data names pins without their numbers, nor are two packages with the same number of leads. Test case `bom-23_order_codes_differ`.

**Fix.** Keep the order codes that fit the circuit, and take the others off the part. When a variant needs another part, write it in the fields of that variant.

**References.** Catalogue `BOM-12`, `BOM-21`; [parts snapshot](../../parts.md).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-23"]`, or for one run with `--set BOM-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-23.difference` | 0.05 | how far the fixed output, gain, zener voltage or load capacitance of two order codes may be apart, as a share of the larger |
| `BOM-23.standoff_difference` | 0.25 | how far the stand-off voltages of two TVS diodes may be apart, as a share of the larger |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-23` reports on it.

### `bom-23_order_codes_differ`

<div class="berc-sheet" markdown>
![The test schematic bom-23_order_codes_differ](../../assets/schematics/bom-23_order_codes_differ.svg#only-light){ width="1359" }
![The test schematic bom-23_order_codes_differ](../../assets/schematics/bom-23_order_codes_differ-dark.svg#only-dark){ width="1359" }
</div>

```text
  warning    BOM-23 #wva    the MPNs of D1 and D2 are not the same part: zener voltage 5.6 V (MM5Z5V6T1G) and 3.6 V (MM5Z3V6T1G)
                            part D1, part D2
                            MM5Z5V6T1G zener voltage = 5.6 V (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            MM5Z3V6T1G zener voltage = 3.6 V (partdb builtin:onsemi/mm5z.toml MM5ZxxxT1G)
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:e536599824b8d467
  warning    BOM-23 #01d    the MPNs of D3 are not the same part: stand-off voltage 58 V (SMAJ58CA) and 36 V (SMAJ36CA)
                            part D3
                            SMAJ58CA stand-off voltage = 58 V (partdb builtin:littelfuse/smaj.toml SMAJ)
                            SMAJ36CA stand-off voltage = 36 V (partdb builtin:littelfuse/smaj.toml SMAJ)
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:878a7805dfaaebee
  warning    BOM-23 #kxc    the MPNs of U1 are not the same part: fixed output 3.3 V (TLV70233DBVR) and 1.8 V (TLV70218DBVR)
                            part U1
                            TLV70233DBVR fixed output = 3.3 V (partdb builtin:ti/tlv702.toml TLV702)
                            TLV70218DBVR fixed output = 1.8 V (partdb builtin:ti/tlv702.toml TLV702)
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:6affd1810640ffd6
  warning    BOM-23 #k8f    the MPNs of U2 are not the same part: gain 20 (INA181A1IDCKR) and 50 (INA181A2IDCKR)
                            part U2
                            INA181A1IDCKR gain = 20 (partdb builtin:ti/ina181.toml INA181)
                            INA181A2IDCKR gain = 50 (partdb builtin:ti/ina181.toml INA181)
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:098491846cfa78c7
  warning    BOM-23 #db6    the MPNs of U5 are not the same part: number of leads 6 (EXAMPLE-6L) and 5 (EXAMPLE-5L)
                            part U5
                            EXAMPLE-6L number of leads = 6 (partdb parts.lock.toml EXAMPLE-6L case (manual))
                            EXAMPLE-5L number of leads = 5 (partdb parts.lock.toml EXAMPLE-5L case (manual))
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:fb016460dc5c126d
  warning    BOM-23 #0tj    the MPNs of U7 are not the same part: number of leads 8 (EXAMPLE-S8) and 10 (EXAMPLE-M10)
                            part U7
                            EXAMPLE-S8 number of leads = 8 (partdb parts.lock.toml EXAMPLE-S8 case (manual))
                            EXAMPLE-M10 number of leads = 10 (partdb parts.lock.toml EXAMPLE-M10 case (manual))
                            fix: keep the MPNs that fit the circuit and take the others off the part; a difference that a variant wants belongs in the variant's own fields
                            input in1:e78e2b8fb587234a
```

BOM-23 also fires on the test schematics of other checks: `rail-23_sibling_voltages`.

<!-- berc:generated-end -->

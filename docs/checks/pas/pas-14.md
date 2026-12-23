# `PAS-14` Wet aluminium electrolytic on a product rated for the cold

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-23, NET-24, CFG-2, CFG-7 |

**Missing:** aluminium series without cold data.

**Data it needs:** graph, part classes, passive roles, passive technology, project file: intent.ambient.

<!-- berc:facts-end -->

**Looks at.** The project's minimum ambient, the capacitor's series and its low-temperature impedance ratio.

**What it catches.** Wet aluminium electrolytic capacitors relied on for filtering, bulk or hold-up on a product whose ambient goes below about −20 °C, when the series' impedance ratio Z(−25 or −40 °C)/Z(20 °C) leaves less than the role needs, or when the project's minimum is below the series' category temperature.

**Why it matters.** The electrolyte's conductivity falls in the cold: at the series' lowest rated temperature the ESR is many times its room-temperature value (TI gives up to 10 times at −40 °C for output capacitors of the LM2596), and below it nothing is specified. A converter's input filter stops filtering, a hold-up capacitor cannot deliver its current, an LDO that needs output ESR in a window leaves it. Polymer and hybrid capacitors change far less.

**Example.** An outdoor sensor rated −40 °C with a general-purpose 85 °C electrolytic of 10 V (impedance ratio 4 at −25 °C and 8 at −40 °C) as the input bulk of a buck: brown-outs at cold start.

**How to check.** For wet aluminium capacitors in roles `InputCap`, `OutputCap`, `InputBulk`, `Hold`, compare the minimum of the board's `ambient` intent (not run without it) with the series' category minimum and report a ratio above a threshold (default 4) at the lowest specified temperature.

better_erc (`erc_checks/src/pas/pas_14.rs`) judges the roles output capacitor, input capacitor, input bulk, bulk and hold. Each order code whose technology is wet aluminium is judged on its own with what the series table or a part file states: the lowest temperature (`temperature_min`) and the largest impedance ratios at −25 °C and −40 °C (`cold_ratio_25`, `cold_ratio_40`), which depend on the rated voltage. The ratio used is the one at the coldest of these temperatures that the ambient reaches, so between −25 °C and −40 °C the real impedance is higher than the finding says. All capacitors of one order code are one finding. A series without these figures is not judged.

The default of `impedance_ratio` is a chosen value: no source states it.

**Fix.** A low-temperature series, a polymer or hybrid capacitor, or ceramics where the value allows.

**References.** Nichicon UUR data sheet, category temperature range and stability at low temperature ([nichicon.co.jp](https://www.nichicon.co.jp/english/series_items/catalog_pdf/e-uur.pdf)); LM2596 data sheet, SNVS124G, section 9.1.3 (p. 17: aluminium electrolytic output capacitors below −25 °C) ([ti.com](https://www.ti.com/lit/ds/symlink/lm2596.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-14"]`, or for one run with `--set PAS-14.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-14.impedance_ratio` | 4 | how many times its impedance at 20 °C a capacitor may have in the cold |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-14` reports on it.

### `pas-14_cold_electrolytics`

<div class="berc-sheet" markdown>
![The test schematic pas-14_cold_electrolytics](../../assets/schematics/pas-14_cold_electrolytics.svg#only-light){ width="2686" }
![The test schematic pas-14_cold_electrolytics](../../assets/schematics/pas-14_cold_electrolytics-dark.svg#only-dark){ width="2686" }
</div>

```text
  warning    PAS-14 #pp4    C2 and C3 UUR1A101MCL1GS is a wet aluminium capacitor whose impedance rises up to 8 times at -40 °C, and the product works down to -40 °C: it filters and holds the supply that much worse at a cold start (estimate)
                            part C2, part C3
                            coldest ambient = -40 °C (project pas-14_cold_electrolytics.berc.toml intent.ambient)
                            UUR1A101MCL1GS impedance at -40 °C over that at 20 °C = up to 8 (datasheet Nichicon data sheet: Aluminum electrolytic capacitors UUR, chip type, high CV, 85 °C, p. 1)
                            largest impedance ratio = 4 (assumed PAS-14.impedance_ratio)
                            fix: a series made for low temperatures, a polymer or hybrid aluminium capacitor, or ceramic ones where the value allows
                            input in1:44dddeb0884c3ca5
```

<!-- berc:generated-end -->

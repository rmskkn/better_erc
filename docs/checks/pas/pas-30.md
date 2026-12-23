# `PAS-30` Ferrite-core inductor whose saturation current is below the converter's current limit

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-6, NET-7, NET-24, CFG-5 |

**Missing:** controllers with a sense resistor; inductors without core and saturation data.

**Data it needs:** graph, part classes, rail voltages, pin roles, signal following, part data, passive technology. **Folds in:** [`RATE-15`](../rate/rate-15.md).

<!-- berc:facts-end -->

**Looks at.** The converter's switch current limit (part data), the inductor's core material and saturation current with its definition, the hottest ambient of the project file.

**What it catches.** A converter's power inductor with a ferrite core whose saturation current is below the converter's peak switch current limit. `RATE-15` covers the peak in normal operation; this check covers overload, short circuit and start-up, where the current goes to the limit.

**Why it matters.** Ferrite saturates hard: past the knee the inductance collapses within a small current step and the current ramps many times faster, overshooting the limit before the controller's blanking time ends. Ferrite's saturation flux also falls with temperature (3C90: about 470 mT at 25 °C, 380 mT at 100 °C), so hot it saturates sooner. Powder and metal-composite cores roll off softly and ride through. Vendors define Isat differently (an inductance drop of 10, 20 or 30 %), and the same ferrite inductor carries about 1.5 times as much current at 30 % as at 10 %; the check normalises before comparing.

**Example.** A 3 A buck with a 4 A switch current limit and a 3.5 A Isat ferrite drum inductor: a short on the output saturates it and the switch fails.

**How to check.** From the regulator's part data (current limit, or the controller's sense resistor and threshold) and the inductor's Isat (with its drop definition and temperature) and core material: report ferrite cores with Isat below the current limit; a soft core gets a note at most.

better_erc (`erc_checks/src/pas/pas_30.rs`) judges switching converters whose part data gives the current limit of the switch inside (`switch_limit`, its typical value) and that have one inductor at the switching node. Each order code is judged on its own. Its core, its saturation current and the loss of inductance that this current is given at come from the parts snapshot, a part file or the series table. The current is converted to a loss of 30 % (`drop`) with the shape of a ferrite's curve (`knee`: 1.5 times as much current at 30 % as at 10 %). A saturation current without a definition counts as given at 10 %. With an `ambient` in the project file the current is reduced by 0.25 %/K (`flux_drop`) up to the hottest ambient. An inductor whose core or saturation current is not known, or whose core is no ferrite, is not judged.

The defaults of `drop`, `drop_unstated` and `knee` are chosen values: no source states them.

**Fix.** An inductor with Isat above the current limit at temperature, or a powder or metal-composite part.

**References.** Bourns SRN6045TA data sheet, inductance over current ([bourns.com](https://www.bourns.com/docs/Product-Datasheets/SRN6045TA.pdf)); Ferroxcube 3C90 material specification, saturation flux at 25 °C and 100 °C ([ferroxcube.com](https://www.ferroxcube.com/upload/media/product/file/MDS/3c90.pdf)); LV14360 data sheet, SNVSAZ1A, inductor selection (p. 18).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-30"]`, or for one run with `--set PAS-30.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-30.drop` | 30 % | the loss of inductance at which a ferrite core counts as saturated |
| `PAS-30.drop_unstated` | 10 % | the loss of inductance that a saturation current is given at when nothing states it |
| `PAS-30.knee` | 1.5 | the current at which a ferrite core loses 30 % of the inductance, over the current at which it loses 10 % |
| `PAS-30.flux_drop` | 0.25 %/K | what a ferrite core's saturation flux loses per kelvin above 25 °C |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-30` reports on it.

### `pas-30_ferrite_saturation`

<div class="berc-sheet" markdown>
![The test schematic pas-30_ferrite_saturation](../../assets/schematics/pas-30_ferrite_saturation.svg#only-light){ width="2752" }
![The test schematic pas-30_ferrite_saturation](../../assets/schematics/pas-30_ferrite_saturation-dark.svg#only-dark){ width="2752" }
</div>

```text
  warning    PAS-30 #yj2    the ferrite core of L1 SRN5040-4R7M saturates near 3.3 A, and U1 limits its switch current at 4.75 A: an overload saturates the inductor before the limit acts
                            part L1, part U1
                            U1 switch current limit = 4.75 A (datasheet SNVSAZ1A table 7.5 p. 6, 25 °C)
                            L1 SRN5040-4R7M saturation current = 3.3 A at 30 % less inductance (datasheet Bourns data sheet: SRN5040 series, semi-shielded power inductors, p. 1)
                            fix: an inductor whose saturation current at temperature is above the switch current limit, or one with a powder or metal composite core, which loses its inductance slowly
                            input in1:d5eabdbad93e0f45
  warning    PAS-30 #rzw    the ferrite core of L4 SRN5040-4R7M saturates near 3.3 A, and U4 limits its switch current at 4.75 A: an overload saturates the inductor before the limit acts
                            part L4, part U4
                            U4 switch current limit = 4.75 A (datasheet SNVSAZ1A table 7.5 p. 6, 25 °C)
                            L4 SRN5040-4R7M saturation current = 3.3 A at 30 % less inductance (datasheet Bourns data sheet: SRN5040 series, semi-shielded power inductors, p. 1)
                            fix: an inductor whose saturation current at temperature is above the switch current limit, or one with a powder or metal composite core, which loses its inductance slowly
                            input in1:ce15c7b14be53c79
  warning    PAS-30 #nzc    the ferrite core of L6 NRS5030T100MMGJ saturates near 3.15 A, and U6 limits its switch current at 4.75 A: an overload saturates the inductor before the limit acts (estimate)
                            part L6, part U6
                            U6 switch current limit = 4.75 A (datasheet SNVSAZ1A table 7.5 p. 6, 25 °C)
                            L6 NRS5030T100MMGJ saturation current = 2.1 A (partdb parts.lock.toml NRS5030T100MMGJ saturation_current (manual))
                            L6 NRS5030T100MMGJ loss of inductance it is given at = 10 % (assumed PAS-30.drop_unstated)
                            ferrite knee = 1.5 (assumed PAS-30.knee)
                            fix: an inductor whose saturation current at temperature is above the switch current limit, or one with a powder or metal composite core, which loses its inductance slowly
                            input in1:b0b2c9ce563cabb6
```

PAS-30 also fires on the test schematics of other checks: `pas-34_beads_as_inductors`.

<!-- berc:generated-end -->

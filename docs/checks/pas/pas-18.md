# `PAS-18` Silver thick-film resistors in a sulfur environment

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | mid, depends on NET-24, CFG-2, CFG-7 |

**Data it needs:** graph, part classes, passive technology, project file: intent.environment.

<!-- berc:facts-end -->

**Looks at.** The project's `environment`, and the series of the thick film resistors by their order codes.

**What it catches.** Standard thick-film chip resistors (silver inner electrodes) on a product whose environment contains sulfur compounds: industrial plants, automotive engine bays, near rubber, tyres and gaskets, agriculture, oil and gas, places with diesel exhaust or volcanic air.

**Why it matters.** Sulfur reaches the silver under the protective coat at its edge and turns it into silver sulfide, which does not conduct: the resistor goes open after months or years, first the smallest cases. Anti-sulfur series use a gold or palladium-rich electrode or a barrier and survive.

**Example.** A pump controller with ordinary 0402 thick-film resistors in a wastewater plant: field returns after two years with open pull-ups.

**How to check.** On a board whose `environment` intent contains `sulfur` (not run on a board that states no environment), report thick-film resistors whose series is not anti-sulfur.

better_erc (`erc_checks/src/pas/pas_18.rs`) runs on a board whose `environment` under `[intent]` lists `sulfur`, and is not run where the key is missing. It reports in one finding the thick film resistors with an order code of a series known not to resist sulfur: one whose maker sells the resistant kind as another series. An order code of an unknown series, or none, says nothing. A conformal coating is not known to the check: waive the finding there.

**Fix.** Anti-sulfur series (Vishay CRCW-SR, Panasonic ERJ-S and ERJ-U, Yageo AF), thin-film or metal-strip parts (sulfur resistant by construction), or conformal coating as a partial remedy.

**References.** Vishay, *CRCW-SR e3 Sulfur Resistant Thick Film Chip Resistors* (p. 1); Panasonic, *Anti-Sulfurated Thick Film Chip Resistors, ERJ S and ERJ U*, AOA0000C334 (p. 1); Yageo, *Anti-sulfurated chip resistors, automotive grade, AF series* (p. 2).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-18` reports on it.

### `pas-18_resistors_in_sulfur`

<div class="berc-sheet" markdown>
![The test schematic pas-18_resistors_in_sulfur](../../assets/schematics/pas-18_resistors_in_sulfur.svg#only-light){ width="1755" }
![The test schematic pas-18_resistors_in_sulfur](../../assets/schematics/pas-18_resistors_in_sulfur-dark.svg#only-dark){ width="1755" }
</div>

```text
  warning    PAS-18 #ddf    R1 (RC0402FR-0710KL) and R2 (CRCW040210K0FKED) are thick film resistors not made for sulfur, on a board whose environment has it: the silver under the terminations turns into sulfide and the resistor goes open
                            part R1
                            related: part R2
                            R1 anti_sulfur = no (datasheet Yageo data sheet: Anti-sulfurated chip resistors, automotive grade, AF series, product specification V.12 (3 Feb 2026), p. 2)
                            R2 anti_sulfur = no (datasheet Vishay data sheet: CRCW-SR e3 superior sulfur resistant thick film chip resistors, document 20116, p. 1)
                            fix: the sulfur-resistant series of the maker, or thin film
                            input in1:a1c64880fa3c5010
```

<!-- berc:generated-end -->

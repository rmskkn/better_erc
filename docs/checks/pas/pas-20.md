# `PAS-20` Consumer-grade passives on an automotive design

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-24, CFG-2, CFG-7 |

**Missing:** a run with only `ambient` stated.

**Data it needs:** graph, part classes, passive technology, project file: intent.environment.

<!-- berc:facts-end -->

**Looks at.** The project's `environment` and `ambient`, and whether the series of each order code of a capacitor, resistor, inductor or ferrite bead is qualified to AEC-Q200.

**What it catches.** Capacitors, resistors and inductors of commercial series (Murata GRM, TDK C, Yageo RC) on a project whose intent is automotive, where AEC-Q200 series exist (Murata GCM, TDK CGA, Yageo AC).

**Why it matters.** AEC-Q200 qualification covers temperature cycling, humidity, board flex and vibration at automotive levels and comes with change control; a commercial part may be the same die or may not. Customers and audits ask for it, and it is cheapest to choose at design time.

**Example.** An automotive CAN node with GRM capacitors throughout: the customer's PPAP asks for AEC-Q200 evidence on every passive.

**How to check.** Report passives whose series is not AEC-Q200 (series table, part-store `aec_q200`): a warning on a board whose intent is `automotive`, a suggestion on one whose intent is `industrial` or harsh (`vibration`, an `ambient` beyond −40 to 85 °C), nothing on other boards, and not run on a board that states no intent.

better_erc (`erc_checks/src/pas/pas_20.rs`) is not run on a board whose project file states no `environment` under `[intent]`. It reports the passives with an order code of a series known to have no qualification, in one finding for each kind of part: a warning for `automotive`, a suggestion for `industrial`, `vibration` or an `ambient` beyond −40 to 85 °C (`min_ambient`, `max_ambient`). A series counts as not qualified when its own document says nothing of AEC-Q200 or its maker sells the qualified parts as another series; an order code of an unknown series says nothing.

The defaults of `min_ambient` and `max_ambient` are chosen values: no source states them.

**Fix.** The AEC-Q200 series of the same vendor and size.

**References.** Murata, *Chip Multilayer Ceramic Capacitors for General Purpose*, GRM series; Yageo, *General purpose chip resistors RC_L series* and *Anti-sulfurated chip resistors, automotive grade, AF series*; KEMET, *Technical Overview of Flex Mitigation Solutions*, qualification per AEC-Q200 ([PDF](https://www.mouser.com/pdfdocs/TechnicalOverviewofFlexMitigationSolutions.pdf)).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-20"]`, or for one run with `--set PAS-20.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-20.min_ambient` | -40 °C | an `ambient` that goes below this makes the place a harsh one |
| `PAS-20.max_ambient` | 85 °C | an `ambient` that goes above this makes the place a harsh one |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-20` reports on it.

### `pas-20_commercial_passives`

<div class="berc-sheet" markdown>
![The test schematic pas-20_commercial_passives](../../assets/schematics/pas-20_commercial_passives.svg#only-light){ width="1359" }
![The test schematic pas-20_commercial_passives](../../assets/schematics/pas-20_commercial_passives-dark.svg#only-dark){ width="1359" }
</div>

```text
  warning    PAS-20 #15f    Capacitors of commercial series on a board for a vehicle, without AEC-Q200 qualification (temperature cycles, humidity, vibration, board flex): C1 (GRM188R71H104KA93D) and C2 (CL10B104KB8NNNC)
                            part C1
                            related: part C2
                            C1 aec_q200 = no (datasheet Murata, Chip Multilayer Ceramic Capacitors for General Purpose catalog (Cat.No.C02E), 18 Jan 2021, p. 5)
                            C2 aec_q200 = no (datasheet Samsung Electro-Mechanics, Multilayer Ceramic Capacitors catalog (Dec 2025), p. 9)
                            fix: the AEC-Q200 series of the same maker in the same size and value
                            input in1:f73d922897fd6174
  warning    PAS-20 #ahz    Resistors of commercial series on a board for a vehicle, without AEC-Q200 qualification (temperature cycles, humidity, vibration, board flex): R1 (RC0402FR-0710KL)
                            part R1
                            R1 aec_q200 = no (datasheet Yageo data sheet: General purpose chip resistors RC_L series, product specification V.14 (14 Nov 2025), p. 1-2)
                            fix: the AEC-Q200 series of the same maker in the same size and value
                            input in1:74025637ad0ba2c6
```

PAS-20 also fires on the test schematics of other checks: `pas-18_resistors_in_sulfur`.

<!-- berc:generated-end -->

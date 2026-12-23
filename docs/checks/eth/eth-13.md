# `ETH-13` Magnetics not rated for the design

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on CFG-5 |

**Missing:** boards that supply PoE; Pulse parts.

**Data it needs:** graph, part classes, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** Every part number given for an Ethernet transformer or a jack with one inside, with its isolation voltage and PoE rating from the part data, and whether its centre taps on the cable's side lead to a PoE powered device controller.

**What it catches.** Magnetics or a magjack with an isolation rating below 1500 Vrms, or not specified for PoE on a board that carries PoE current through the centre taps.

**Why it matters.** The 1500 V isolation is what separates a building's cabling from the board; below it the product fails the hipot test of its safety approval. PoE puts up to several hundred milliamps of DC through each centre tap; magnetics not designed for it saturate when the two halves of a winding carry unequal current, and the data link degrades exactly when the device draws power.

**Example.** A PoE design built on Pulse H1102, the part SNLA079 Table 5 lists for typical applications, where the same table points to H2019 for PoE applications.

**How to check.** The isolation must be at least `min_isolation`, 1500 V RMS for one minute. A rating in DC volts is compared with the peak of that voltage. When the cable-side centre taps lead through a rectifier, ferrites or inductors to the inputs of a powered device controller, every part number needs a PoE rating, the second sources too. Magnetics without part data are not judged, and neither are boards that supply power over Ethernet.

**Fix.** PoE-rated magnetics (or magjack) with 1500 Vrms isolation, matched to the PHY type (`ETH-1`).

**References.** SNLA079 §10.2, Table 4 (isolation 1500 Vrms HPOT), Table 5 (H1102 typical, H2019 PoE); TPS2378 §7.4.11 (1500 Vac); Wikipedia, Power over Ethernet.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."ETH-13"]`, or for one run with `--set ETH-13.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `ETH-13.min_isolation` | 1500 V | least RMS voltage the magnetics isolate for one minute; a DC rating is compared with its peak |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only ETH-13` reports on it.

### `eth-13_magnetics_ratings`

<div class="berc-sheet" markdown>
![The test schematic eth-13_magnetics_ratings](../../assets/schematics/eth-13_magnetics_ratings.svg#only-light){ width="2116" }
![The test schematic eth-13_magnetics_ratings](../../assets/schematics/eth-13_magnetics_ratings-dark.svg#only-dark){ width="2116" }
</div>

```text
  warning    ETH-13 #av1    Ethernet magnetics J2 (ARJM11D7-009-AB-EW2): the current of power over Ethernet flows through J2.2 (VC1-) and J2.7 (VC1+), and the datasheet gives no rating for it
                            part J2
                            related: pin J2.2, pin J2.7
                            PoE rating = none (datasheet ARJM11-G schematic 009 p. 16, 100Base-T part numbers p. 4, without PoE)
                            fix: magnetics rated for power over Ethernet, with the same pinout
  warning    ETH-13 #f99    Ethernet magnetics T1 (749010012A): the current of power over Ethernet flows through T1.10 (CT_LINE2) and T1.15 (CT_LINE1), and the datasheet gives no rating for it
                            part T1
                            related: pin T1.10, pin T1.15
                            PoE rating = none (datasheet 749010012A schematic p. 1, no current rating for PoE among the properties p. 2)
                            fix: magnetics rated for power over Ethernet, with the same pinout
  warning    ETH-13 #8ap    Ethernet magnetics T1 (749010012A): isolation of 1.5 kV RMS, below 1.55 kV RMS
                            part T1
                            isolation = 1.5 kV RMS (datasheet 749010012A electrical properties p. 2, 1 min)
                            least isolation = 1.55 kV RMS (project eth-13_magnetics_ratings.berc.toml checks.ETH-13.min_isolation)
                            fix: magnetics that isolate the voltage the design needs
                            input in1:065931839319f1ee
  warning    ETH-13 #jaq    Ethernet magnetics T2 (749010012A): isolation of 1.5 kV RMS, below 1.55 kV RMS
                            part T2
                            isolation = 1.5 kV RMS (datasheet 749010012A electrical properties p. 2, 1 min)
                            least isolation = 1.55 kV RMS (project eth-13_magnetics_ratings.berc.toml checks.ETH-13.min_isolation)
                            fix: magnetics that isolate the voltage the design needs
                            input in1:065931839319f1ee
  warning    ETH-13 #8q7    Ethernet magnetics T3 (7490220122): isolation of 1.5 kV RMS, below 1.55 kV RMS
                            part T3
                            isolation = 1.5 kV RMS (datasheet 7490220122 electrical properties p. 2, 1 min)
                            least isolation = 1.55 kV RMS (project eth-13_magnetics_ratings.berc.toml checks.ETH-13.min_isolation)
                            fix: magnetics that isolate the voltage the design needs
                            input in1:065931839319f1ee
```

<!-- berc:generated-end -->

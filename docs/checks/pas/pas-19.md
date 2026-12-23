# `PAS-19` Thin-film or small thick-film resistor where pulses or ESD arrive

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-7 |

**Missing:** snubber, inrush and discharge resistors (RATE-27).

**Data it needs:** graph, part classes, signal following, passive technology, passive roles.

<!-- berc:facts-end -->

**Looks at.** Resistors in series with the pins of a connector that a cable, card or plug from outside goes into, with the protection of the line on their board side; the technology, the case and the pulse grade of every order code.

**What it catches.** Small (0402, 0201) thin-film and standard thick-film resistors in positions that take pulses: series resistors on connector lines in front of protection, the resistor of an RC input filter at a connector.

**Why it matters.** ESD and surge energy concentrate in the trimming cut of the film and shift the value or open it. Small chips have little mass for a pulse and a lower ESD rating: 400 V (human body model) for a thick film Vishay CRCW and 500 V for a thin film TNPW in 0402, 2000 V for both in 1206. Anti-surge thick-film, MELF and carbon composition parts are built for it. The energy of a known pulse against the part's pulse curve is `RATE-27`; this check is the technology on an exposed line, where the pulse is not known.

**Example.** A 100 Ω 0402 thin-film resistor between a USB data line connector and an ESD diode: after an ESD event the line works but the resistor has drifted to 200 Ω.

**How to check.** For resistors in role `ConnectorSeries` ahead of the protection, report thin film and thick film below a case size (default 0603) not of an anti-surge series.

better_erc (`erc_checks/src/pas/pas_19.rs`) reads the connectors that leave the board from their kind, `cable_length` and `hot_plug` under `[connectors]`; a plain header counts as internal. It reports a resistor between such a connector and a diode or protection IC when nothing on the connector side takes the strike, and an order code is a chip below case 0603 (`min_length`, 1.6 mm) of thin film, or of thick film of a series known as general-purpose. One finding for a connector. Capacitors of 10 nF and more from the connector side to ground take the strike (a chosen value: the 150 pF of the IEC 61000-4-2 generator at 8 kV charge them to 120 V), and the resistor behind them is right. A resistor behind the clamp, on a supply net or on a line without any protection (`CONN-1`) is not reported, nor one without an order code. Inrush limiters, discharge resistors and snubbers see a pulse that can be computed, which is the work of `RATE-27`. A thin film chip of case 0603 and up passes: its rated discharge voltage is that of a thick film chip of the same size.

The default of `min_length` is a chosen value: no source states it.

**Fix.** Anti-surge thick-film (Panasonic ERJ-P, Rohm ESR, Vishay CRCW-HP), thin-film MELF (Vishay MMA, MMB), or a larger case.

**References.** Vishay, *D/CRCW e3 Standard Thick Film Chip Resistors*, document 20035, electrostatic discharge by size (p. 9); Vishay, *TNPW e3*, document 28758, the same test (p. 14); Panasonic, *Anti-Surge Thick Film Chip Resistors, ERJ P*, AOA0000C331 (p. 1); Rohm, *Anti-surge Chip Resistors, ESR series*; Vishay, *12 Things to Know About Resistors in Pulse Load Applications* (p. 3: thin film, thick film and MELF).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-19"]`, or for one run with `--set PAS-19.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-19.min_length` | 1.6 mm | the body length from which a chip resistor takes the strikes on a line: 1.6 mm is case 0603 |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-19` reports on it.

### `pas-19_resistor_ahead_of_clamp`

<div class="berc-sheet" markdown>
![The test schematic pas-19_resistor_ahead_of_clamp](../../assets/schematics/pas-19_resistor_ahead_of_clamp.svg#only-light){ width="2252" }
![The test schematic pas-19_resistor_ahead_of_clamp](../../assets/schematics/pas-19_resistor_ahead_of_clamp-dark.svg#only-dark){ width="2252" }
</div>

```text
  warning    PAS-19 #96t    R10 (RC0402FR-07100RL) is a small chip resistor between J5 and the protection of the line: it takes every discharge into the connector, and the value drifts or the film opens
                            part R10
                            related: net /IN10, part J5, pin J5.1
                            R10 technology = thick_film (datasheet Yageo data sheet: General purpose chip resistors RC_L series, product specification V.14 (14 Nov 2025), p. 2, 4-7)
                            fix: the ESD diode on the connector side of the resistor; else an anti-surge thick film resistor, a MELF resistor or a larger case
                            input in1:6579919b40634594
  warning    PAS-19 #z97    R1 (RC0402FR-07100RL) and R2 (RT0402BRD07100RL) are small chip resistors between J1 and the protection of the line: they take every discharge into the connector, and the value drifts or the film opens
                            part R1, part R2
                            related: net /IN1, net /IN2, part J1, pin J1.1, pin J1.2
                            R1 technology = thick_film (datasheet Yageo data sheet: General purpose chip resistors RC_L series, product specification V.14 (14 Nov 2025), p. 2, 4-7)
                            R2 technology = thin_film (datasheet Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026), p. 2)
                            fix: the ESD diode on the connector side of the resistor; else an anti-surge thick film resistor, a MELF resistor or a larger case
                            input in1:aaeea9defcba1421
```

<!-- berc:generated-end -->

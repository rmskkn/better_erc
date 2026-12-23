# `PAS-25` Current-sense shunt whose technology limits the accuracy

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-23, NET-24, RPT-11 |

**Missing:** the error of the whole measurement; shunt symbols with four pins have no role yet.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles.

<!-- berc:facts-end -->

**Looks at.** The value, technology and terminals of each resistor that an amplifier, a monitor or an ADC measures a current with.

**What it catches.** Resistors used as current shunts (between a sense amplifier's inputs, or in a converter's current-sense path) that are standard thick-film chips, or two-terminal parts below about 10 mΩ where the terminations and solder are a sizeable part of the value. Kelvin routing and copper in the path are `ANA-4` and `ANA-23`.

**Why it matters.** Metal-strip and metal-plate shunts have elements under 20 ppm/K, but the whole part including its copper terminals is specified at ±75 ppm/K at best and ±400 ppm/K below 1 mΩ (Vishay WSL). Thick-film chips are worse and pulse-sensitive. At a few milliohms the solder joints add enough resistance that ADI measured a 22 % error on a 0.5 mΩ part without Kelvin pads, under 1 % with a four-pad layout.

**Example.** A 5 mΩ 1206 thick-film chip as a motor-current shunt: the reading drifts with the motor's heating and the shunt shifts after a stall.

**How to check.** For resistors with role `Shunt`, report thick-film technology, and values below a threshold (default 10 mΩ) in a two-terminal part; include the whole-part TCR in the measurement error with `RPT-11`.

better_erc (`erc_checks/src/pas/pas_25.rs`) takes the resistors below 1 Ω that sense inputs or an ADC measure across. A part with a thick film order code is a warning. A part below 10 mΩ (`two_terminal_min`) with two terminals is a suggestion when that is all: sense lines from the inner edges of its pads make up for most of it. A shunt that only a converter reads sets its current limit, which needs no such accuracy, and is not reported. The temperature coefficient of the part is among the facts of the finding; the error of the whole measurement is not computed.

The default of `two_terminal_min` is a chosen value: no source states it.

**Fix.** A metal-element shunt (Vishay WSL, Rohm PMR, wide-terminal types), a four-terminal part below 10 mΩ, Kelvin pads.

**References.** V-WSL; ADI-SHUNT; R-PMR; R-LTR.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-25"]`, or for one run with `--set PAS-25.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-25.two_terminal_min` | 0.01 Ω | a shunt below this value needs four terminals |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-25` reports on it.

### `pas-25_shunt_technology`

<div class="berc-sheet" markdown>
![The test schematic pas-25_shunt_technology](../../assets/schematics/pas-25_shunt_technology.svg#only-light){ width="2825" }
![The test schematic pas-25_shunt_technology](../../assets/schematics/pas-25_shunt_technology-dark.svg#only-dark){ width="2825" }
</div>

```text
  warning    PAS-25 #ese    R1 is the 50 mΩ shunt that U1 measures across: it is a thick film part, whose value moves with temperature and after overloads
                            part R1
                            related: part U1
                            technology = thick film (sch pas-25_shunt_technology.kicad_sch)
                            fix: a metal strip or metal plate shunt
                            input in1:59677cd3c24b1c1a
  warning    PAS-25 #gha    R3 is the 20 mΩ shunt that U3 measures across: it is a thick film part (RL1206FR-070R02L), whose value moves with temperature and after overloads
                            part R3
                            related: part U3
                            technology = thick film (datasheet Yageo data sheet: Low ohmic chip resistors RL series, product specification V.3 (7 Apr 2023), p. 2)
                            fix: a metal strip or metal plate shunt
                            input in1:ec888dfcfffccb60
  suggestion PAS-25 #pbj    R2 is the 5 mΩ shunt that U2 measures across: it has two terminals, and below 10 mΩ their solder joints are a sizeable part of the value
                            part R2
                            related: part U2
                            two_terminal_min = 10 mΩ (derived PAS-25 default)
                            fix: a metal strip or metal plate shunt with four terminals, or the sense lines taken from the inner edges of the pads
                            input in1:917a2b2a57d9b0dc
```

PAS-25 also fires on the test schematics of other checks: `ana-23_kelvin_lines`.

<!-- berc:generated-end -->

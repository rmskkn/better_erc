# `RATE-17` Electrolytic or tantalum without derating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, CFG-5 |

**Missing:** the source's real impedance; surge behind a regulator or load switch is taken as limited.

**Data it needs:** graph, part classes, values, rails, rail voltages, signal following.

<!-- berc:facts-end -->

**Looks at.** The technology and the rated voltage of each tantalum, aluminium electrolytic and polymer capacitor, the voltage across it, and what supplies its rail.

**What it catches.** Aluminium electrolytic or tantalum capacitors run close to their rated voltage, and in particular solid tantalum capacitors without the customary 50 % voltage derating, or placed on a low-impedance rail (a battery, a strong supply) with no resistance to limit the inrush current.

**Why it matters.** Solid tantalum capacitors fail short, and the failure is often a fire: a defect in the dielectric heats under current, and on a low-impedance rail the current is limited by nothing. The industry's long-standing rule is to run them at no more than half their rated voltage; KYOCERA AVX's paper allows 80 % only with lower MTBF and higher leakage, and recommends limiting the surge current across low-impedance sources. Aluminium electrolytics fail more gently but age faster near their rating and at high temperature.

**Example.** A 16 V tantalum on a 12 V battery rail: 75 % of rating on a source that can deliver hundreds of amps into a short. The 50 % rule asks for a 25 V part (or a polymer or ceramic part instead).

**How to check.** The technology comes from the parts snapshot, else from the library symbol, the `Description` field or the value (`TANT`), else from the footprint. A technology taken from the footprint makes the finding an estimate. A capacitor that nothing names is not judged.

Two things are checked:

- **Rating.** The rated voltage must be at least the working voltage times the derating factor of the technology: `derating.tantalum_capacitor_v` (2), `tantalum_polymer_capacitor_v`, `polymer_capacitor_v` and `electrolytic_capacitor_v` (1.25 each). The factor 2 is the 50 % rule; 1.25 is a chosen margin. The rating comes from the `Voltage` field or the value. Where the parts snapshot has the rating and the technology, [`RATE-1`](rate-1.md) judges it, and a capacitor that `RATE-1` reports is left out here.
- **Surge.** A solid tantalum capacitor to ground is reported when only batteries or connectors supply its rail and nothing but fuses, ferrites, net ties and 0 Ω resistors is in between, whatever its rating. A polymer tantalum is not.

The check does not know the source's impedance. Behind a regulator or a load switch on the board, the surge is taken as limited.

**Fix.** Double the voltage rating, use polymer tantalum or ceramic capacitors, or add series resistance or a soft-start FET in front of tantalums on low-impedance sources.

**References.** AVX derating (abstract: "a minimum of 50% voltage derating should be applied"; conclusion on 80 % use and low impedance sources); Wikipedia, Tantalum capacitor "Rated and category voltage" and "Surge voltage" ([en.wikipedia.org/wiki/Tantalum_capacitor](https://en.wikipedia.org/wiki/Tantalum_capacitor)).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only RATE-17` reports on it.

### `rate-17_tantalum_and_electrolytic`

<div class="berc-sheet" markdown>
![The test schematic rate-17_tantalum_and_electrolytic](../../assets/schematics/rate-17_tantalum_and_electrolytic.svg#only-light){ width="1517" }
![The test schematic rate-17_tantalum_and_electrolytic](../../assets/schematics/rate-17_tantalum_and_electrolytic-dark.svg#only-dark){ width="1517" }
</div>

```text
  warning    RATE-17 #py7   C1 (solid tantalum): 16 V rated, 12 V working (+12V (12 V) to GND (0 V)), 1.33× < 2×
                            part C1
                            related: net +12V, net GND
                            technology = solid tantalum (sch rate-17_tantalum_and_electrolytic.kicad_sch)
                            Value = 16 V (sch rate-17_tantalum_and_electrolytic.kicad_sch)
                            working voltage = 12 V (derived voltage from the net name)
                            derating.tantalum_capacitor_v = 2 (derived default derating.tantalum_capacitor_v)
                            fix: a higher voltage rating
                            input in1:23b2303a44a7210a
  warning    RATE-17 #c7w   C3 (aluminium electrolytic): 25 V rated, 24 V working (+24V (24 V) to GND (0 V)), 1.04× < 1.25×
                            part C3
                            related: net +24V, net GND
                            technology = aluminium electrolytic (sch rate-17_tantalum_and_electrolytic.kicad_sch)
                            Value = 25 V (sch rate-17_tantalum_and_electrolytic.kicad_sch)
                            working voltage = 24 V (derived voltage from the net name)
                            derating.electrolytic_capacitor_v = 1.25 (derived default derating.electrolytic_capacitor_v)
                            fix: a higher voltage rating
                            input in1:d3ee901db48aaf2c
  warning    RATE-17 #eb1   C5 (solid tantalum): it sits on +9V_IN, which J1 supplies, with nothing in between that limits the surge current
                            part C5
                            related: net +9V_IN, part J1
                            technology = solid tantalum (sch rate-17_tantalum_and_electrolytic.kicad_sch)
                            power source = J1 (derived a battery or connector is the only source of the rail)
                            fix: a series resistor or a soft-start MOSFET in front of it, or a ceramic or polymer capacitor
                            input in1:58d4ffd3d99407ea
```

<!-- berc:generated-end -->

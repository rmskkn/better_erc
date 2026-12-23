# `PAS-8` Piezoelectric ceramic on a low-noise, high-impedance node in a product that vibrates

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-7, NET-23, NET-24, CFG-2 |

**Missing:** sensor amplifier inputs.

**Data it needs:** graph, part classes, values, rails, pin roles, signal following, passive roles, passive technology, project file: intent.environment.

<!-- berc:facts-end -->

**Looks at.** The pins of regulators and references where noise counts, the dielectric of each order code of the capacitors there, and `environment` under `[intent]` in the [project file](../../project-file.md) (not run without it).

**What it catches.** Class 2 or 3 ceramic capacitors on nodes where a few microvolts matter and the impedance is high: the SET pin of the LT3045 family, the NR, BYP and REF pins of low-noise regulators and references, PLL loop filters, the inputs of high-gain sensor front ends, in a product the project marks as subject to vibration or mechanical shock.

**Why it matters.** Ferroelectric ceramics are piezoelectric: vibration and thermal transients make them generate a voltage. The LT3045 datasheet: "given the high SET pin impedance, any piezoelectric response from a ceramic SET pin capacitor generates significant output noise – peak-to-peak excursions of hundreds of µVs", in a regulator specified for 0.8 µVrms. It allows "any non-piezoelectrically responsive (tantalum, electrolytic, or film) capacitor" there, noting electrolytics' higher 1/f noise and that leakage still counts (`PAS-2`).

**Example.** An LT3045 powering a clock synthesiser on a drone, with a 4.7 µF X7R on SET: the phase noise shows the motor vibration.

**How to check.** On a board whose `environment` lists `vibration`, the check reports class 2 and 3 ceramics at a noise reduction or bypass pin (role `NoiseFilter`), at the `SET` pin of a regulator (`SetBypass`), and at a reference pin on a net of its own (`RefDecoupling`). It also reports them where the part data of a chip excludes them with a selection that has `intent = "vibration"`, and then quotes the datasheet. One finding covers the capacitors of one part. A reference on a supply rail is not judged, and a capacitor that `PAS-1` reports for its dielectric is left out.

PLL loop filters are `PAS-6`'s whether the board vibrates or not. The inputs of sensor amplifiers are not recognized.

**Fix.** Film (PPS, PEN), C0G where the value allows, or a tantalum whose leakage fits `PAS-2`; mechanically, smaller cases and soft mounting help.

**References.** LT3045 p. 17 to 18 ("Stability and Output Capacitance", piezoelectric noise generators); LT3042 and LT3094, the same section; KEM-C0G ("No piezoelectric noise").

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-8` reports on it.

### `pas-8_vibration`

<div class="berc-sheet" markdown>
![The test schematic pas-8_vibration](../../assets/schematics/pas-8_vibration.svg#only-light){ width="717" }
![The test schematic pas-8_vibration](../../assets/schematics/pas-8_vibration-dark.svg#only-dark){ width="717" }
</div>

```text
  warning    PAS-8 #e86     C1 (X7R ceramic) is at U1.7 (SET), a quiet node of high impedance, on a board that vibrates: such a ceramic is piezoelectric and turns vibration into noise there
                            part C1
                            related: pin U1.7
                            C1 = X7R ceramic (sch pas-8_vibration.kicad_sch)
                            datasheet = any piezoelectric response from a ceramic SET pin capacitor generates significant output noise (LT3045 p. 18, high vibration environments) (partdb builtin:adi/lt3045.toml LT3045)
                            fix: a film capacitor, C0G (NP0) where the value allows it, or a tantalum capacitor whose leakage the pin tolerates
                            input in1:08c383b653993826
  warning    PAS-8 #tsz     C3 (X7R ceramic) is at U3.4 (NR), a quiet node of high impedance, on a board that vibrates: such a ceramic is piezoelectric and turns vibration into noise there
                            part C3
                            related: pin U3.4
                            C3 = X7R ceramic (sch pas-8_vibration.kicad_sch)
                            fix: a film capacitor, C0G (NP0) where the value allows it, or a tantalum capacitor whose leakage the pin tolerates
                            input in1:6524400c93b6c393
```

<!-- berc:generated-end -->

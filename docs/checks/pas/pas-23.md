# `PAS-23` Thick-film resistors in a high-voltage measuring divider

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on NET-5, NET-23, NET-24, RPT-6 |

**Missing:** dividers whose voltage is not known.

**Data it needs:** graph, part classes, values, rail voltages, pin roles, signal following, passive roles, passive technology.

<!-- berc:facts-end -->

**Looks at.** The voltage of the divider's upper end, the technology and voltage coefficient of each resistor in its upper leg, and its share in the ratio.

**What it catches.** A divider that measures a high voltage (a DC bus, a mains rectifier, an insulation monitor) built from standard thick-film chip resistors of high value in small cases, where the error from their voltage coefficient is larger than the measurement allows. The voltage rating of each part is `RATE-9`'s.

**Why it matters.** Thick film conducts through a matrix of particles in glass; the more voltage across it, the more paths open, so its resistance falls with voltage (the voltage coefficient is always negative). High resistivity inks, small parts and more than a few volts make it significant: high-voltage thick-film series still specify 10 to 25 ppm/V, and general-purpose parts are not specified at all. At several hundred volts across the top resistor that is a percent-level error that depends on the voltage, so calibration at one point does not remove it. Thin film specifies under 1 ppm/V.

**Example.** A 400 V bus measured through 4 × 1 MΩ 0805 thick film into a 10 kΩ bottom resistor: the reading is high by an amount that grows with the bus voltage.

**How to check.** For dividers found by `RPT-6` whose top end sits on a net above a threshold (default 50 V), compute the voltage per resistor and, with the series' voltage coefficient (or a thick-film default as an estimate), the ratio error; report above the role's budget.

better_erc (`erc_checks/src/pas/pas_23.rs`) takes the dividers in front of an ADC whose upper end is 50 V or more (`volts_min`) from ground, above or below it, from the rail voltages or the project file. For each thick film resistor of the upper leg it multiplies the voltage across it, its voltage coefficient and its share in the ratio, and reports a sum above 0.2 % (`error_max`). A thick film part without a stated coefficient is taken at 25 ppm/V (`thick_film_vcr`), the upper end of what high-voltage series specify, and the finding is an estimate: a general-purpose part can be worse. In the example above each resistor has 100 V across it, and the reading moves by about 0.25 %.

The defaults of `volts_min` and `error_max` are chosen values: no source states them.

**Fix.** Thin-film high-voltage chips (Vishay TNPV), dedicated high-voltage series with a specified coefficient (Vishay CRHV, Yageo RV), more resistors in series, or a lower voltage per part.

**References.** TT-VCR; V-CRHV; V-TNPV; V-BASICS.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."PAS-23"]`, or for one run with `--set PAS-23.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `PAS-23.volts_min` | 50 V | the lowest voltage of a divider that is judged |
| `PAS-23.thick_film_vcr` | 25 ppm/V | the voltage coefficient of a thick film resistor for which no source states one |
| `PAS-23.error_max` | 0.2 % | how much the voltage across the resistors may move the reading |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only PAS-23` reports on it.

### `pas-23_high_voltage_divider`

<div class="berc-sheet" markdown>
![The test schematic pas-23_high_voltage_divider](../../assets/schematics/pas-23_high_voltage_divider.svg#only-light){ width="1932" }
![The test schematic pas-23_high_voltage_divider](../../assets/schematics/pas-23_high_voltage_divider-dark.svg#only-dark){ width="1932" }
</div>

```text
  warning    PAS-23 #njj    R10, R11, R12 and R13 are thick film resistors with up to 99.8 V across in the divider from /HV_NEG (-400 V) to U2: at about 25 ppm/V the reading moves by 0.25 % with the voltage, more than 0.2 % (estimate)
                            part R10, part R11, part R12, part R13
                            related: net /HV_NEG, part U2
                            /HV_NEG voltage = -400 V (project pas-23_high_voltage_divider.berc.toml nets."/HV_NEG".voltage)
                            error_max = 0.2 % (derived PAS-23 default)
                            R10 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R11 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R12 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R13 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            fix: thin film or high-voltage resistors with a stated voltage coefficient, or more resistors in series
                            input in1:dadba3da8f344929
  warning    PAS-23 #s9q    R1, R2, R3 and R4 are thick film resistors with up to 99.8 V across in the divider from /HV_BUS (400 V) to U1: at about 25 ppm/V the reading moves by 0.25 % with the voltage, more than 0.2 % (estimate)
                            part R1, part R2, part R3, part R4
                            related: net /HV_BUS, part U1
                            /HV_BUS voltage = 400 V (project pas-23_high_voltage_divider.berc.toml nets."/HV_BUS".voltage)
                            error_max = 0.2 % (derived PAS-23 default)
                            R1 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R2 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R3 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            R4 voltage coefficient = 25 ppm/V (assumed PAS-23.thick_film_vcr)
                            fix: thin film or high-voltage resistors with a stated voltage coefficient, or more resistors in series
                            input in1:290eb4c332f85357
```

<!-- berc:generated-end -->

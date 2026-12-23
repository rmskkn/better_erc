# `BOM-10` Value that doesn't parse or isn't a standard series value

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on IMP-6 |

**Data it needs:** graph, part classes, values.

<!-- berc:facts-end -->

**Looks at.** Parsed values (`IMP-6`).

**What it catches.** A value written in a form the tools cannot read (`4,7 k`, `4k7 Ohm`, `4K7R`) or one that is not in any E series (`4.8k`).

**Why it matters.** Values that do not parse make every value-based check skip the part; odd notation also confuses humans (`4R7` vs `4k7`). A value outside the series can still be bought only as a special or a high-precision part, which is often a typo.

**Example.** `5k` written for 5.1 kΩ (5.00 kΩ is in no E series, E96 has 4.99 kΩ), `10K` vs `10k` mixed, `2.2 K` with a space.

**How to check.** Resistor, capacitor and inductor values are read in the unit their part class gives (`erc_analysis::value::Values`, `erc_checks/src/bom/bom_10.rs`), on the parts the variant fits: a value that does not read is reported, and so is odd notation (more than one space before the multiplier, a small `r`, an `R` after a multiplier, a decimal comma, the unit as a separate word, text after the value that is no tolerance, rating or dielectric). A value in no E series up to E192 is reported with the nearest E24 and E96 values. A resistor below `max_shunt` (1 Ω) is a current shunt and is sold in round values such as 5 mΩ, so it is held to no series. Values of other classes (a crystal's frequency, a fuse's current) are read but not held to a series.

**Fix.** One notation across the project (`4k7`, `100n`); values from the series the parts come from.

**References.** E series (E24, E96 values); FEATURES.md (`BOM-10`, `IMP-6`).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BOM-10"]`, or for one run with `--set BOM-10.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BOM-10.max_shunt` | 1 ohm | a resistor below this value is a current shunt, sold in round values (5 mΩ) too: it is held to no E-series |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOM-10` reports on it.

### `bom-10_values`

<div class="berc-sheet" markdown>
![The test schematic bom-10_values](../../assets/schematics/bom-10_values.svg#only-light){ width="1195" }
![The test schematic bom-10_values](../../assets/schematics/bom-10_values-dark.svg#only-dark){ width="1195" }
</div>

```text
  warning    BOM-10 #d58    C2: `4.8n` 4.8 nF is in no E-series (nearest E24 4.7 nF, E96 4.75 nF)
                            part C2
                            class = capacitor (derived class from the library symbol)
                            Value = 4.8n (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #y65    C3: `4,7u` a decimal comma
                            part C3
                            class = capacitor (derived class from the library symbol)
                            Value = 4,7u (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #e8v    L2: `10x` does not read as an inductance
                            part L2
                            class = inductor (derived class from the library symbol)
                            Value = 10x (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #8p5    R11: `5k` 5 kΩ is in no E-series (nearest E24 5.1 kΩ, E96 4.99 kΩ)
                            part R11
                            class = resistor (derived class from the library symbol)
                            Value = 5k (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #qa1    R13: `4k7 Ohm` the unit apart from its value
                            part R13
                            class = resistor (derived class from the library symbol)
                            Value = 4k7 Ohm (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #sh0    R4: `10x` does not read as a resistance
                            part R4
                            class = resistor (derived class from the library symbol)
                            Value = 10x (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #etw    R5: `4.7  k` more than one space before the multiplier
                            part R5
                            class = resistor (derived class from the library symbol)
                            Value = 4.7  k (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #jsm    R6: `4r7` a small `r` for ohms
                            part R6
                            class = resistor (derived class from the library symbol)
                            Value = 4r7 (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
  warning    BOM-10 #xqp    R7: `10kR` `R` after a multiplier
                            part R7
                            class = resistor (derived class from the library symbol)
                            Value = 10kR (sch bom-10_values.kicad_sch)
                            fix: one notation across the project (`4k7`, `100n`, `2R2`), values from the E-series the parts come from
```

BOM-10 also fires on the test schematics of other checks: `ana-16_gain_resistor_range`, `dec-2_too_little_on_a_rail`, `draw-23_dnp_text`, `gnd-2_isolated_converters`, `gnd-5_parts_across_barrier`, `hs-9_choke_on_lanes`, `mem-9_vref_vtt`, `pas-23_high_voltage_divider`, `pas-34_beads_as_inductors`, `pas-36_choke_for_a_slow_bus`, `pas-6_timing_capacitors`, `pin-13_series_diode`, `pin-14_ringing_inputs`, `pin-16_sagging_inputs`, `pin-5_unclamped_inputs`, `rail-21_derated_output_caps`, `rail-26_slow_rectifiers`, `rate-20_termination_fault`, `rf-1_tuning_network`, `rf-8_dc_feeds`, `ser-13_can_termination_place`, `ser-14_can_split_termination`, `ser-9_rs485_termination`.

<!-- berc:generated-end -->

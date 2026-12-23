# What an order code says

The order code of a passive names its maker and series, and with them its technology, size, tolerance and voltage. better_erc reads these from the code itself, so a check knows a tantalum capacitor from a ceramic one without a field for it. This page is for anyone who adds a series.

Two kinds of files hold what is known, and no code is written for a series:

- a scheme file for each series or family of series in [`erc_parts/schemes`](https://github.com/romixlab/better_erc/tree/main/erc_parts/schemes): how the order code is built, and what each position means;
- one table, [`erc_parts/data/series.toml`](https://github.com/romixlab/better_erc/blob/main/erc_parts/data/series.toml): the facts that a scheme file has no words for.

An order code is read only as a whole. A code that is cut off, that has a character its scheme does not know, or that another maker's name stands beside gives nothing. If several schemes read one code, only what they agree on counts.

## Scheme files

The scheme files are written in the language of the crate `mpn_schemes`, whose own schemes are read too. A file in `erc_parts/schemes` with the same `id` and a higher `version` replaces the one of the crate. This is a part of `yageo/rt.toml`:

```toml
[scheme]
id = "yageo.rt"
version = 1
maker = "YAGEO"
class = "resistor.chip"
title = "Yageo RT thin film high precision chip resistors"
sources = [
  { doc = "Yageo data sheet: Thin film chip resistors RT series, product specification V.17 (12 Feb 2026)", url = "...", fetched = "2026-12-23", pages = "2" },
]

[implies]
technology = "thin_film"

[[segment]]
name = "tolerance"
param = "tolerance"
note = "p. 2 (2)"
table = { B = "±0.1%", D = "±0.5%", F = "±1%" }

[[example]]
mpn = "RT0603DRE0756RL"
params = { case_eia = "0603", tolerance = "±0.5%", tcr = "±50ppm/K", resistance = "56Ω" }
source = "data sheet p. 2, ordering example"
```

- `[implies]` holds what is true of every part of the series.
- Each `[[segment]]` is one position of the code, in order. `note` names the page that explains it.
- Each `[[example]]` is an order code with the values it must give. The tests read all of them.

Copy every code from the maker's datasheet or part numbering document, not from a distributor's listing. Leave out a code that the document does not list: a part with that code then has no reading, which is better than a wrong one.

A new file also needs its line in `erc_parts/src/series/embedded.rs`. A test fails if one is missing.

## The table

A row of `series.toml` names a scheme and gives facts. The document is one of the `[docs]` at the top of the file, with the page.

```toml
[[series]]
scheme = "kemet.t491"
doc = "T491 p. 1"
facts = { technology = "ta_mno2", polarized = true }
```

If the fact holds for some codes only, `when` lists the codes of a segment. `"S*"` stands for every code that begins with `S`:

```toml
[[series]]
scheme = "example.mlcc"
when = { design = ["S", "Y*"] }
doc = "EX p. 8"
facts = { termination = "soft" }
```

If the value depends on a code, `[series.by.SEGMENT]` gives a value for each:

```toml
[[series]]
scheme = "example.chip"
doc = "EX p. 5"

[series.by.size]
power = { "0402" = 0.0625, "0603" = 0.1 }
```

Numbers are in SI base units. A fact of the table replaces the scheme's own word for the same parameter, and a later row an earlier one.

Write a fact into the scheme file if the scheme language can state it. The table is for the rest: the kind of a tantalum capacitor, cores and shielding, soft termination, safety classes, sulfur resistance, and a power or working voltage that depends on the size.

## The parameters

| Parameter | Value |
|---|---|
| `technology` | Capacitors: `mlcc`, `ceramic_disc`, `ta_mno2`, `ta_polymer`, `tantalum` (kind not stated), `al_wet`, `al_polymer`, `al_hybrid`, `film_pp`, `film` and others. Resistors: `thick_film`, `thin_film`, `metal_film`, `metal_foil`, `metal_strip`, `wirewound` and others |
| `dielectric` | A ceramic's code: `C0G`, `X7R`. `NP0` is written `C0G` |
| `tolerance`, `tcr` | A band: `{ minus = 1, plus = 1, unit = "%" }` |
| `rated_voltage`, `rated_voltage_ac`, `working_voltage` | V. `working_voltage` is the limit of a resistor |
| `leakage` | A, the most at the rated voltage and room temperature, for a part whose maker gives one number |
| `leakage_cv`, `leakage_floor` | The leakage as a share of C·V: `0.01` for 0.01·C·V in µA, µF and V, and the current in A that it does not go below |
| `leakage_x85`, `leakage_x105`, `leakage_x125` | How many times that leakage the maker allows at 85, 105 and 125 °C |
| `insulation`, `insulation_rc` | The least insulation resistance of a ceramic or film capacitor, in Ω and in Ω·F: `10e9` and `500` for "10 GΩ or 500 MΩ·µF, whichever is less" |
| `power` | W, at the temperature that the datasheet rates it for |
| `pulse_10us`, `pulse_100us`, `pulse_1ms`, `pulse_10ms`, `pulse_100ms`, `pulse_1s` | W: the power that a resistor takes in one rectangular pulse of that length, from the single-pulse graph of its data sheet |
| `ripple_current` | A, RMS: the ripple current of a capacitor at 100 kHz and its highest temperature. Leave it out if the data sheet gives only another frequency |
| `dv_dt` | V/s: the steepest voltage slope of a film capacitor at its rated voltage. A data sheet that says 10 V/µs is `10e6` |
| `termination` | `standard`, `soft`, `fail_open` or `series_stack` |
| `safety_class` | The IEC 60384-14 class, `X1` to `X3` or `Y1` to `Y4`, or `none` for a series whose maker does not certify it |
| `core`, `shielding`, `construction` | Inductors and beads |
| `thermal_ageing` | Inductors: `true` if heat makes the core lose more for good, `false` if the maker states that it does not. A `powder_iron` core without it counts as one that ages |
| `isat`, `isat_drop` | The saturation current of an inductor in A, and the loss of inductance in percent that the data sheet gives it at. State both from one document |
| `irms`, `irms_rise` | The current of an inductor in A that heats it by `irms_rise`, in K. State both from one document |
| `temperature_max` | °C: the highest temperature that an inductor may have, with its own heating included. For an electrolytic capacitor, the temperature that `lifetime` holds for |
| `lifetime` | h: the rated life of an electrolytic capacitor at `temperature_max` |
| `temperature_min` | °C, may be negative: the lowest ambient temperature that a capacitor is specified for |
| `cold_ratio_25`, `cold_ratio_40` | The largest impedance of an electrolytic capacitor at −25 °C and at −40 °C over that at 20 °C |
| `aec_q200`, `anti_sulfur`, `polarized` | `true` or `false` |

`erc_model/src/passive.rs` lists all of them with their units and words.

## One part instead of a series

A part whose order code has no scheme gets its facts in a [part file](part-database.md), in the table `[part.passive]`:

```toml
[part.passive]
technology = { is = "ta_polymer", doc = "DS1234 p. 1" }
esr = { is = 0.025, doc = "DS1234 table 2 p. 4" }
```

## Which source counts

`cx.passive_tech()` collects what every source states of a passive. The first source of this list that states a parameter gives its value, and the others stay visible as conflicts if they differ:

1. the [parts snapshot](parts.md);
2. a part file, `[part.passive]`;
3. the order code;
4. a field of the part: `Dielectric`, `Voltage`, `Tolerance`, `Power`, `Package`, `TCR`, `Technology`;
5. the Value field, such as `4u7 X7R 25V`;
6. the board's default for a field, such as `DEFAULT_C_DIELECTRIC`;
7. the description and keywords, such as `CAP CER`;
8. the symbol and footprint. A technology read from a footprint is an assumption: an unpolarized chip capacitor up to 1210 counts as a ceramic one.

A name that is more exact goes before a general one: if the snapshot says `tantalum` and the order code `ta_polymer`, the part is a polymer tantalum.

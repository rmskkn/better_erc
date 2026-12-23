# The check engine

The check engine, the crate `erc_checks`, runs the checks of the [catalogue](checks.md) on a design read into the [board model](model.md) and returns one report. This page is for anyone who calls better_erc from Rust or writes a check: it explains what a run does, what a finding holds, how the report is rendered and how a check states the data it needs.

## Running the checks from Rust

The shortest way in is the library crate `better_erc`, which re-exports the whole core. Open a design by its path, run the checks and print the report:

```rust
use better_erc::{CheckOptions, Format, Project, Render};
use std::path::Path;

let project = Project::open(Path::new("hw/board"))?;
let run = project.check(&CheckOptions::default())?;
print!("{}", run.render(Format::Text, Render::default()));
std::process::exit(run.verdict.exit.code().into());
```

This is what `berc check hw/board` does. The `berc` command line tool is a thin client of the library: everything it does is available here.

`Project::open` takes a design file, or a directory with one design in it. In a directory it takes the `.kicad_pro` when there is exactly one, else the one file an importer is surest about; several equally likely files are an error that names them. It also reads the [project file](project-file.md) and the [parts snapshot](parts.md) beside the design.

`Project::open_files(main, others)` opens a design whose files were picked one by one, as the app's Altium and OrCAD pickers do. `Project::variants()` lists the design's variants.

## Choosing what a run does

`CheckOptions` holds everything a CI job decides:

```rust
use better_erc::{CheckOptions, Need, Severity, read_baseline};

let opts = CheckOptions {
    require: vec![Need::Layout],
    fail_on: Severity::Warning,
    baseline: Some(read_baseline(Path::new("berc-baseline.json"))?),
    ..CheckOptions::default()
};
```

- `run` is the engine's `RunOptions`: the variant to check by name, the check ids or categories to run (`only`, such as `I2C-3` or `BOM`), and the settings (`config`) over the project file's. A variant applies the DNP flags and field overrides of KiCad 10 variants.
- `require` lists needs that every board must have, such as the layout.
- `fail_on` is the lowest severity that fails the run; the default is `error`.
- `baseline` is a previous JSON report; with it, only new findings fail.
- `today` is the day waiver expiry dates are judged against.

## What the run returns

`Project::check` returns a `CheckRun` with the directory, the main file, the importer's name, the `report` and the `verdict`. `render(format, render)` turns the report into text, JSON, SARIF or Markdown; `Render` says whether text is coloured and whether related subjects are listed.

The `Verdict` is the outcome as a CI job sees it. Its `exit` is one of three values:

| `Exit` | Code | When |
|---|---|---|
| `Clean` | 0 | nothing at or above `fail_on`, every required need there |
| `Findings` | 1 | findings at or above `fail_on`; with a baseline, new ones only; candidates never count |
| `Unavailable` | 3 | a required need is missing on a board; wins over `Findings` |

A run that cannot start returns a `CheckError` instead, which is exit code 2. Its causes are a path that does not exist, a directory with no design or several, a failed import, an unknown variant or check, an unreadable baseline or one of another schema, a wrong project file or parts snapshot, and a file that a path setting names but that cannot be read.

## How a run goes

The engine runs board by board, in six steps:

1. **Availability.** For every [need](#needs-the-data-a-check-requires) of the checks, the engine works out what this board has: available, partial (known for some parts, with how many), or missing, with the reason.
2. **Checks.** Every check whose needs are all there runs, in parallel, on one shared context, `Ctx`. The context builds each analysis the first time a check asks for it and keeps it, so a check pays only for what it uses and nothing is computed twice.
3. **Not run.** A check with a missing need is reported as `NotRun { check, need, hint }`. The hint says why the data is missing and what would provide it, followed by the "Looks at" text of the check's page.
4. **Overlaps.** A check that overlaps another (the catalogue's `≈`) supersedes that check's finding on the same subjects. The other finding is dropped and named in `also`, shown as `(also RAIL-1)`. A finding on a group also folds in the overlapping check's findings on its members, when it lists their subjects with `covers`: `LOGIC-2` reports two controllers once and covers `SHORT-7` on each line between them. It never covers a finding more severe than itself. What it covers is not part of its fingerprint.
5. **Causes.** A finding that follows from another check's finding is folded under it: `RAIL-9` (no headroom) under `RAIL-3` (a wrong regulator). The table `erc_checks::cause::CONSEQUENCES` lists the pairs of checks and which subjects their findings must share; a pair belongs there only when correcting the cause always settles the consequence. Unlike an overlap, a consequence says something else, so it stays in the report, marked with `folded_into`. The cause takes the highest severity of its consequences and keeps its own in `own_severity`. A waived cause, or one whose check is off or not selected, folds nothing.
6. **Order.** Findings come worst first, then in catalogue order of category and number.

Below the path entry, `erc_checks::run_imported` runs the engine on a design that is already imported, and `run` on a bare `Design`:

```rust
use better_erc::checks::{RunOptions, run_imported};
use better_erc::model::{DirFiles, ImportOptions};

let files = DirFiles("hw/board".into());
let imported = better_erc::kicad::project::read(&files, "board.kicad_pro", &ImportOptions::default())?;
let report = run_imported(&imported, &RunOptions::default())?;
println!("{}", report.to_text());
```

## What a finding holds

Every check reports the same `Finding` type. The fields a caller reads most are the check id, the severity, the message and the subjects:

| Field | What it holds |
|---|---|
| `check` | the catalogue id (`I2C-1`) |
| `severity` | `error`, `warning`, `suggestion` or `info`: the catalogue's, or the project's override; raised to that of its worst consequence |
| `own_severity` | what its own check gave it, when a consequence raised it |
| `folded_into` | the check, fingerprint and id of the finding that names its cause |
| `confidence` | `certain`, `estimate` or `candidate` (see [How certain a finding is](#how-certain-a-finding-is)) |
| `board`, `subjects` | the board, and the nets, parts, pins, sheets, labels or pads it is about, each with its id and name (`net /SDA`, `part R3`) |
| `related` | what else the message names, such as the pull-downs beside a bus's pull-ups |
| `message`, `fix` | what is wrong on this design, and how to fix it |
| `facts` | the facts it rests on, each with its source: `R601 = 3 kΩ` from the sheet file, a threshold from the check's default or the project file |
| `fingerprint` | the check id and the sorted subject names: what waivers and baselines key on |
| `short_id` | a few characters that name it in this run, printed as `#k3f` |
| `input_hash` | the hash of the values the verdict rests on, for checks that judge values |
| `waiver` | the project file's waiver that matched it, and whether it applied |
| `explain`, `locations`, `also` | the check's page, the sheet files and positions involved, the overlapping checks folded in |

The fingerprint leaves `related` out, so adding a related subject keeps waivers and baselines valid. For drawing checks the fingerprint ends in `@` and 8 hex digits of the drawn items' UUIDs, so two labels of one name are two findings.

A finding also carries `variant` and `state`: the variant it was found in, and a named power state, which a project cannot set yet.

## How certain a finding is

A finding is `certain` when every fact it rests on comes from the design or a stated source. It is an `estimate` when one fact is assumed, such as a part class taken from the designator prefix, or reconstructed, such as a Smart PDF property bound to its part by where its popup is drawn. A Smart PDF's netlist, read from its bookmarks, is as certain as a netlist file.

A `candidate` is not a rule. It comes from a judgement check and is a list for a person or a language model to look at; it never counts as an error and never fails a run.

## The report and its formats

`Report` holds the whole run:

- `summary`: each board (tool, sheets, parts, nets, variants, layout or not), the counts per severity without the folded findings, how many are folded, and how many checks ran, did not run and are planned.
- `checks`: every catalogue check with its status: `ran` with its finding count and time, `not_run` with need and hint, or `planned`.
- `findings` and `candidates`.
- `notes`: what the importer read past, what an analysis could not place, and needs known for only some parts.
- `baseline`: after a compare with a previous report, how many findings are new and unchanged, and which baseline findings are gone. Findings match by board and fingerprint.
- `waivers`: every waiver of the project file and what it met.

`to_json` writes the report with a versioned schema (`schema: 1`, `erc_checks::report::SCHEMA_VERSION`), and `from_json` reads it back. Optional fields such as `baseline` are absent when empty. The other renderings are for people and tools:

- `to_text`, and `to_text_color` with ANSI colours: findings worst first, grouped by category, then the style checks' findings (`STYLE`) as `Drawing style`, candidates, fixed findings, checks that did not run with what would enable each, the notes and a summary line.
- `to_text_with` and `to_markdown_with` take a `Render`. Its `merge` field, on by default, shows the findings of one check and severity whose messages differ only in names and values as one block (`report::alike`). Every finding is named in it.
- `to_markdown`: a headline with the counts, the baseline delta and a table of the findings, with the rest folded in `<details>`, for a pull request comment.
- `to_sarif(uri_base, main)`: SARIF 2.1.0 for code scanning, described below.

The SARIF log has one rule per check that ran or found something. Each finding is a result at the schematic file and line of its symbols, else the label files of its nets, else the design file alone. The levels map error to `error`, warning to `warning`, and suggestion and info to `note`; a candidate is `kind: review` with level `none`. A partial fingerprint `berc/v1` lets code scanning track a finding across commits, related subjects become `relatedLocations`, and checks that did not run become notifications.

The symbol's line comes from the KiCad reader. Its s-expression reader borrows atoms from the file text, so it finds the line of any expression without tracking positions while parsing.

## Needs: the data a check requires

A `Need` is the contract between a check and the design. A check declares its needs, and the engine asks the same analyses the check will use whether the data is there. On the command line, `--require` takes a need by its slug, shown in brackets.

| Need | Available when |
|---|---|
| `Graph` (`graph`) | the board has parts |
| `PartClasses` (`part-classes`) | always; partial when some parts are classed only by their designator prefix |
| `Values` (`values`) | parts have a value; partial when only some do |
| `Rails` (`rails`) | some net reads as a rail or a ground |
| `RailVoltages` (`rail-voltages`) | rails carry a voltage, from their name or the project file; partial when only some do |
| `Variant` (`variant`) | the design states what is fitted: a KiCad schematic or netlist, variants or DNP flags |
| `Layout` (`layout`) | the board file was read |
| `Drawing` (`drawing`) | the design came from KiCad schematics (labels, no-connect flags), not a netlist or a PDF |
| `Geometry` (`geometry`) | the sheets' drawing was read: symbol boxes, wires, text extents |
| `ColourTheme` (`colour-theme`) | a KiCad colour theme was given (`--theme`) |
| `EcadProject` (`ecad-project`) | a KiCad project file was read with the schematics |
| `PartsLock` (`parts-lock`) | a [parts snapshot](parts.md) is beside the project |
| `Libraries` (`libraries`) | the setting `libraries.read` is `yes` and the design is a KiCad one; not for a board linked to the project |
| `MultiBoard` (`multi-board`) | the design joins boards through connectors |
| `Project(key)` (`project:KEY`) | the run sets the setting `key`; for a path setting such as `drawing.notes`, its files were read |

`PowerStates` (`power-states`) is available when a connector or battery brings a rail in: without one, no rail is followed back to a source, and nothing says which rails go off together.

`PassiveRoles` (`passive-roles`) is available when the circuit shows what the passives are for; partial when it does so for some only.

`PassiveTech` (`passive-tech`) is available when it is known what every fitted passive is made of; partial when that is known of some only.

## Values: where a part's value comes from

A check reads a part's value from the model (`Part::value`), never a tool's field by its name. The importer fills it by the tool's convention, as a fact whose note names the field: KiCad's `Value`, and Altium's `Value`, else `Comment`, where Altium designers put an IC's part number. The field itself stays as the tool wrote it.

`erc_analysis::value::value_text` gives the text a value was read from: a KiCad variant's override of `Value` first, then the field the value came from. A finding can then name it, as `Value` or `Value (from Comment)`.

## Thresholds and settings

A check's thresholds are `Param`s in its `CheckMeta`, each with a name, a default, a unit and a one-line description. `I2C-9`, for example, declares `min_pull_up` (2200 Ω) and `max_pull_up` (10 kΩ). A check reads one with `cx.param(&META, "min_pull_up")`, and a finding names where the value came from: the check's default or the project file.

`Config` is what a project changes: a severity per check, a value per `CHECK-ID.param`, shared settings by their own names (`drawing.pin_lead`), checks to leave out, net facts and derating factors. The project file and `--set` fill it, and `--set` wins.

A path setting (unit `paths`, such as `drawing.notes`) names files relative to the project directory, separated by commas. `Project::check` reads them before the run, and a file it cannot read stops the run with an error.

## Input hashes: keeping waivers honest

A [waiver](waivers.md) matches a finding by its fingerprint, which changes only when the subjects change. A check that judges values (a rating against a working voltage, part data against a requirement) therefore also names each input of its verdict, so that a waiver goes stale when an input changes:

```rust
cx.finding(&META)
    .part(c)
    .input("C4.Vworking", vworking)
    .input("Mpn1.rated_voltage", rated)
    .input("derating.ceramic_capacitor_v", cx.derating().ceramic_capacitor_v)
    .fact("derating", k, cx.derating().source("ceramic_capacitor_v"))
    .message(..)
    .build()
```

The builder hashes the inputs with `erc_checks::finding::input_hash`: the `name=value` lines sorted and hashed, written `in1:` and 16 hex digits. The order of the inputs does not matter, and any changed name or value gives another hash.

Name every value the verdict rests on, and only those. A value that does not change the verdict would make waivers stale for nothing.

The derating factors come from the project file's `[derating]` table through `cx.derating()`, with defaults in code, so a check that needs them always runs. `source(name)` says where a factor came from, for the finding's facts.

## The catalogue inside the binary

The catalogue `docs/checks.md` and the check pages `docs/checks/<category>/<id>.md` are embedded at build time, so these work offline:

- `erc_checks::list()`: every catalogue check with its severity, tier, needs and state, implemented or planned; `list_for(report)` adds what a run did with each.
- `erc_checks::explain(id)`: the catalogue line and the page of any check, without the page's generated parts.
- The not-run hints, which quote each page's "Looks at" paragraph.

The catalogue is the source of truth for ids, severities and tiers. The test `erc_checks/tests/catalogue.rs` parses it and fails when a registered check's id, category, severity or tier differs from its line, when its page has no `**Looks at.**` paragraph, or when it declares an overlap that no catalogue line marks with `≈`.

## Which checks are implemented

`berc checks list` shows every catalogue check with its state. `berc checks list --status planned` lists the checks without code, and `berc checks list --project hw/board --status ran` the ones that ran on a design. Each check's page under [Checks](checks.md) shows its test schematics and what better_erc reports on them. How to add a check is in [Developing better_erc](development.md#adding-a-check).

## The analyses a check builds on

The crate `erc_analysis` holds what the checks build on. `Ctx` holds the design, the board, the variant checked and the project's `Config`, and builds each analysis on first use. Every derived fact carries `Provenance::Derived { rule }`, or `Assumed` for a guess, so a finding can name the rule it rests on.

The analyses a check author reaches for most:

| Accessor | What it holds | Need |
|---|---|---|
| `cx.view()` | the board as the variant checked mounts it: `fitted`, `in_bom`, `field`, `value_text` | `Variant` |
| `cx.classes()` | each part's `PartClass` (resistor, Schottky diode, N-channel MOSFET, USB-C connector, buck regulator, ...) | `PartClasses` |
| `cx.values()` | each part's value in the unit its class gives, with tolerance, ratings, dielectric and E-series | `Values` |
| `cx.power()` | rails with their voltages and sources, grounds, ground groups joined at DC, switching nodes | `Rails` |
| `cx.feeds()` | the source pins of each net, and the parts that carry power between nets | `Rails` |
| `cx.power_states()` | which rails can be off while others are on, and why ([below](#how-power-states-are-found)) | `PowerStates` |
| `cx.passive_roles()` | what each resistor, capacitor, inductor and ferrite bead is for, with the pins it serves ([below](#how-passive-roles-are-found)) | `PassiveRoles` |
| `cx.passive_tech()` | what each resistor, capacitor, inductor and ferrite bead is made of, and its ratings, each with its source ([below](#how-a-passives-technology-is-found)) | `PassiveTech` |
| `cx.i2c()` | the I2C buses: pull-up pairs, devices, ties, translators, segments | `Graph`, `PartClasses` |
| `cx.drawing()` | every label with its scope, sheet pins matched with hierarchical labels, no-connect flags | `Drawing` |
| `cx.scenes()` | each sheet as drawn: every item with its box, and the wires, pins and labels that touch | `Geometry` |

Other analyses are plain functions over the board or the view:

- `package`: a part's case size, mount type and board side, from its footprint.
- `access`: where a probe reaches a net, and the nets joined by 0 Ω links.
- `supply`: the power-input pins on a net and the capacitors from it to a ground.
- `pull`: pull-ups and pull-downs, also one series part away.
- `analog`: op-amp, comparator and sense-amplifier pins by name.
- `connector`: shell and mounting pins, Type-C contacts by number or name.
- `interface`: USB, MDIO, CAN, SD, DDR and lane pins by name.
- `pin_name`: the debug, bus and control functions a pin name states.
- `names`: active-low markers, differential pair halves, numbered families, GPIO numbers.

The observable analyses have test schematics of their own in `test_schematics/analyses` (see [Developing better_erc](development.md#the-test-schematics)).

### How part classes are decided

A library symbol decides by its library and name: `Device:R`, `Transistor_FET:*`, `Regulator_Linear:*`, `MCU_*`, `Connector:USB_C_*`. A kind that the name leaves open is taken from the symbol's description (`P-Channel`, `Schottky`, `bidirectional TVS`, `step-down`).

A symbol of an unknown library is classed by its description and keywords, matched as whole words in order, so a `gate driver` is no MOSFET and a `load switch` no switch. The designator prefix is the last resort: an assumption, which makes a finding an estimate.

### How rails and grounds are found

A net is a rail by its name, by a power symbol on it (not `PWR_FLAG`), or by the power pins on it; a ground by its name or by pins named like a ground. The name grammar reads:

- voltage tokens: `+3V3`, `3V3`, `-5V`, `12V0`, `3.3V`, `3P3V`;
- power words: `VDD*`, `VCC*`, `VBUS`, `VBAT`, `VIN`, `VSYS`, `VREF`, `AVDD`, `V+`, `V-`, and `VEE` as a negative rail;
- ground words: `GND*`, `AGND`, `PGND`, `VSS*`, `CHASSIS`, `SHIELD`, `EARTH`, `PE`, `0V`;
- signal words (`EN`, `PG`, `SENSE`, `FB`, `SCL`, `TX`, `BST`, ...), which make a name a signal whatever voltage it mentions: `VDD_EN`, `SCL1_3V3`.

A rail name ending in `S` or `SP` (`VIO_S`, `VBUS_SP`) names a sense or set-point copy: that net is a rail only with a power pin, a power symbol or a regulator on it. The sheet path is left out of the name, and auto-named nets have no name to read.

A net that only its name makes a rail is a signal when logic outputs alone drive it: an output, bidirectional, tri-state or open-drain pin of an IC, no power pin on the net, and no output of a regulator, a load switch or a generic IC's pin named like a supply (`OUT`, `VOUT`). `SW_5V` from a GPIO into a buffer, and `USB_VBUS` from a hub's `PRTPWR` pin into a divider, are signals; `+5V0_X` from an LDO's `output`-typed `VO` stays a rail.

A regulator's bootstrap node is never a rail: a net on a regulator pin named `CB`, `CBOOT`, `RBOOT`, `BST`, `BOOT` or `BOOST`, and a name with the word `BST` or `BOOT` (`5V0_BST`).

A rail's voltage keeps every source: the name's reading and the project file's, which ranks first. Grounds joined by a fitted net tie, jumper, 0 Ω resistor, ferrite or inductor form one ground group. A switching node, the net between an IC and an inductor that no name makes a rail, is neither rail nor ground.

### How power states are found

`cx.power_states()` answers whether one rail can be off while another is on: `off_while(off, on)` gives the shortest reason, with the parts and pins it rests on, such as `U2.3 (PA0) switches off U3.3 (EN)` or `J1 is absent`. A reason from the schematic goes first. Where it has none, a state of the project file answers, with the file as the source.

Power enters at the sources: connectors and batteries. A connector is no source when a converter on the board makes its rail, or when a USB port, barrel jack or battery feeds that rail. Converters, load switches, transistors, diodes and series parts take the power on, each under a condition:

| What sets the enable, gate or base | The part is on |
|---|---|
| its own input, or no enable pin at all | always |
| another rail, or the power-good output of its converter | while that rail is on, or off where the polarity asks for it |
| a pin of an MCU or another IC, a connector or a switch, also through transistors | as that pin says: it can be switched off |
| nothing known | not known |

A rail with several feeds, such as two diodes or a power multiplexer, is on while one of them brings power. A MOSFET whose body diode points along the current is always on, so a reverse-polarity transistor is no switch.

The states are `everything on`, one with each switched supply off, one with each source absent and, on boards with more than two sources, one with each source alone. `unpowered(state, ..)` lists the parts without supply in a state.

An answer that rests on something the schematic does not state, such as an enable that nothing drives or a rail chosen by an analog switch, is an assumption. A rail that is not followed back to a source has no answer. Firmware is not read, so a pin that can switch a supply counts as one that does. Leakage through a body diode or a disabled boost converter is not counted as power.

### How passive roles are found

`cx.passive_roles()` says what each fitted resistor, capacitor, inductor and ferrite bead is for. `get(part)` gives the roles of a part, `with_role(role)` the parts with a role, and `serving(part)` the passives around an IC. Each role names the passive's own two pins, so the elements of a resistor array are told apart, and the pins it serves.

A part may have several roles: the capacitor between two regulators is the output capacitor of one and the input capacitor of the other. A part whose circuit shows no role has none.

| Read from | Roles |
|---|---|
| the pin it is on | soft-start, bootstrap, compensation, loop filter, setting resistor and its bypass, noise filter, timing, internal supply, reference, feedback and ADC dividers, gate resistor, shunt |
| the converter of the rail | output and input capacitors, power inductor |
| the rail | bulk, input bulk at a connector, decoupling, discharge, rail filter, damping |
| the parts beside it | snubber, gain, integrator, hysteresis, crystal load, LED resistor, signal filter, coupling, bias choke, peak detector, line termination |
| the two nets alone | ground link, barrier Y capacitor, mains X capacitor (both nets in the net class `Mains`), 0 Ω link |

Capacitors count as a converter's from 1 µF, or from the largest on the rail where that is smaller; those on the converter's own sheet go first. Without a layout, a decoupling capacitor serves the supply pins of its rail that are on its sheet.

A role that follows from a pin's function, a converter, a value or a net is derived; one that the part database asks for names the entry. A role that only the shape of the circuit suggests, such as a coupling capacitor or a series termination, is an assumption, so a finding on it is an estimate.

### How a passive's technology is found

`cx.passive_tech()` gives each fitted passive a `Passive` with every statement about it: the parameter, the value, the source and, for a statement about one order code, its MPN field. The sources and their order are in [What an order code says](part-series.md#which-source-counts).

| Call | Answer |
|---|---|
| `best(param)` | the statement of the most trusted source |
| `each(param)` | one answer for each order code, `None` where nothing is stated |
| `conflicts(param)` | the statements that contradict the best one |
| `technology()`, `dielectric_class()`, `tolerance_pct()` | what holds whichever order code is mounted, `None` if one of them is not known |

A part may name several order codes, and any of them may be mounted. A check that asks whether a capacitor is safe in its place therefore uses `each` or `technology()`, not `best`.

`None` means that no source tells, and is never a pass. `what_would_tell()` names the field to add, for the note of the check. A technology that only the footprint suggests is an assumption, so a finding that rests on it is an estimate.

### How I2C buses are found

A bus is a pair of nets named alike with `SCL` and `SDA`, and its pull-up a pair of resistors that meet on one net. Between two buses, a resistor, ferrite, net tie or jumper per line is a tie (one segment), a FET per line a discrete translator, and a translator IC, bus buffer or isolator a translator (one logical bus, several segments). Only the fitted parts of the variant count, so a pull-up made DNP is no pull-up.

### How pin names are read

A pin name is split into alternates at `/` (`PA13/JTMS-SWDIO`) and into words at `_`, `-` and spaces. Each word is matched whole (`SWDIO`, `NRST`, `TXD`, `MOSI`, `EN`, `PGOOD`), past an overbar (`~{RESET}`), a leading `n` or trailing `N` for active low, and a number (`EN2`). A pin named by its port alone (`PA13`) states nothing until alternate functions are known, so the debug, test and clock checks do not judge a part whose pin names state no debug port, UART or reset.

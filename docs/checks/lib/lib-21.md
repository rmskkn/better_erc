# `LIB-21` Symbol or footprint library outside the project's allowed set

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-done">●</span> done | easy, depends on TOOL-10, CFG-2 |

**Data it needs:** graph, project file: libraries.allowed.

<!-- berc:facts-end -->

**Looks at.** The library that each part's symbol comes from, the library in its `Footprint` field, and the allowed libraries in the project file (`libraries.allowed`).

**What it catches.** A symbol's own library, or the library its `Footprint` field names, whose nickname is not one of a configured set of allowed nicknames (an exact name, or a prefix ending `*`). The set is a setting with no default: a project that never sets it gets no finding at all.

**Why it matters.** A project moving its parts onto its own library (`MyLib_*` over KiCad's stock libraries, or a vendor's over a generic one) wants every symbol and footprint to end up there; one left behind, or a copy that sneaked in from a stock library mid-migration, is easy to miss by eye in a schematic with hundreds of parts.

**Example.** A project's convention is `MyLib_*`: every symbol and footprint library should carry that prefix once a board's libraries are migrated. `berc fp check --lib --allow 'MyLib_*'` and `berc fp todo --allow 'MyLib_*'` catch a symbol or footprint from any other library, from a project that uses it, before the symbols are migrated rather than after.

**How to check.** The setting lists the allowed nicknames, separated by commas. A pattern that ends in `*` allows every nickname with that start, any other only the same nickname:

```toml
[libraries]
allowed = "MyLib_*, Connector"
```

The nickname is the text before the colon of `Lib:Name`. All parts that take a symbol or a footprint from one library outside the set are one finding. Power symbols and other symbols that are not parts are not checked, nor is a footprint without a library. The check does not run while the setting is not given. The footprint review has the same rule for a whole symbol library: `berc fp check --lib` and `berc fp todo` take it as `--allow NICKNAME`.

**Fix.** Move the symbol, or its footprint, into one of the allowed libraries, or widen the allowed set if the library is meant to stay.

**References.** None beyond the project's own convention; `TOOL-10`.

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-21"]`, or for one run with `--set LIB-21.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.allowed` | unset | the libraries that symbols and footprints may come from, by nickname, separated by commas; a `*` at the end stands for any ending |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-21` reports on it.

### `lib-21_other_libraries`

<div class="berc-sheet" markdown>
![The test schematic lib-21_other_libraries](../../assets/schematics/lib-21_other_libraries.svg#only-light){ width="964" }
![The test schematic lib-21_other_libraries](../../assets/schematics/lib-21_other_libraries-dark.svg#only-dark){ width="964" }
</div>

```text
  warning    LIB-21 #cbk    J1: symbol from the library Connector, which is not one of the project's (Own_*, Headers)
                            part J1
                            J1 symbol library = Connector (sch lib-21_other_libraries.kicad_sch)
                            libraries.allowed = Own_*, Headers (project lib-21_other_libraries.berc.toml libraries.allowed)
                            fix: take the symbol from one of the allowed libraries, or add Connector to `libraries.allowed`
                            input in1:cec4254138b25c79
  warning    LIB-21 #j69    R1 and R2: symbol from the library Device, which is not one of the project's (Own_*, Headers)
                            part R1, part R2
                            R1 symbol library = Device (sch lib-21_other_libraries.kicad_sch)
                            R2 symbol library = Device (sch lib-21_other_libraries.kicad_sch)
                            libraries.allowed = Own_*, Headers (project lib-21_other_libraries.berc.toml libraries.allowed)
                            fix: take the symbol from one of the allowed libraries, or add Device to `libraries.allowed`
                            input in1:188522b0b45d0c17
  warning    LIB-21 #1gk    R1, R2 and R3: footprint from the library Resistor_SMD, which is not one of the project's (Own_*, Headers)
                            part R1, part R2, part R3
                            R1 footprint library = Resistor_SMD (sch lib-21_other_libraries.kicad_sch)
                            R2 footprint library = Resistor_SMD (sch lib-21_other_libraries.kicad_sch)
                            R3 footprint library = Resistor_SMD (sch lib-21_other_libraries.kicad_sch)
                            libraries.allowed = Own_*, Headers (project lib-21_other_libraries.berc.toml libraries.allowed)
                            fix: take the footprint from one of the allowed libraries, or add Resistor_SMD to `libraries.allowed`
                            input in1:e512902f3ea066a9
```

<!-- berc:generated-end -->

# Developing better_erc

This page is for contributors: how the workspace is laid out, which commands build and test it, how the test schematics work, and how to add a check step by step. It assumes a clone of the repository, a Rust toolchain from [rustup](https://rustup.rs) (the repository pins its version in `rust-toolchain.toml`) and [just](https://github.com/casey/just).

## Building and testing

Every common task is a `just` recipe. A first session in a fresh clone:

```sh
just test       # every test in the workspace
just lint       # clippy with warnings as errors, the format check, the book's check pages up to date
just run        # start the desktop app from this checkout
```

`just jobs=N RECIPE` caps build and test parallelism for that run; without it the tools use every CPU.

The recipes, by what they are for:

| Recipe | What it does |
|---|---|
| `test` | every test, then the crates with the `mx3` part source against a fake mx3 backend; `just test --changed` tests only the crates changed against main and their dependents |
| `test-full` | the same with the full KiCad differential over every hardware board, for CI and before landing |
| `lint` | clippy with `-D warnings`, `cargo fmt --check`, and `erc_book --check` |
| `fmt` | formats all code |
| `run` | starts the app (`better_erc_app`) in release mode |
| `check` | `berc check` on the test schematics against `test_schematics/berc-baseline.json` |
| `check-baseline` | rewrites that baseline after a change in what the checks find |
| `netlists` | exports the test schematics to netlists and to light and dark SVG pictures with kicad-cli, cached by content hash |
| `book` | writes the check pages and the checks' nav of the book from the catalogue and a run of every test schematic |
| `docs`, `docs-build` | serves the book at `http://localhost:8000`, or builds it strict into `site/` |
| `kicad-fixtures`, `netlist-fixtures` | exports the KiCad test fixtures again with kicad-cli 8, 9 and 10 from KiCad's container images (podman) |
| `install`, `deploy` | builds and installs `berc` and the two apps on this PC; `deploy` first pulls main |

`just` alone lists every recipe with its description.

## The crates of the workspace

The core is a chain of crates, each building on the one before: the model, the readers, the analyses, the checks. The library `better_erc` re-exports the core in one dependency, and the binaries sit on top of it.

| Crate | What it is |
|---|---|
| `erc_model` | the [board model](model.md): parts, pins, nets, sheets, variants and layout, every fact with its source; values; the canonical dump; net and placement comparisons |
| `erc_kicad` | the KiCad 8, 9 and 10 reader: schematics with KiCad's connectivity rules, project file, board, netlist |
| `erc_import` | the [importer registry](importers.md) with Altium, OrCAD, pick-and-place and Smart PDF importers |
| `erc_analysis` | analyses over the model: part classes, values, rails and grounds, I2C buses, pin names, pulls |
| `erc_checks` | the [check engine](engine.md), one file per check, the embedded catalogue, the reports |
| `erc_calc` | the [calculations](calculations.md): one file per calculation, each gives the figures of the circuits it finds |
| `erc_parts` | the [parts snapshot](parts.md) the checks read, and the part sources a refresh asks; the [part database](part-database.md) |
| `erc_step` | the STEP reader behind the 3D model checks of [footprint review](footprint-review.md) |
| `erc_levels` | the [signal-level database](signal-levels.md) |
| `better_erc` | the library: all of the above, plus diff, footprint review, probe access and field placement |
| `berc` | the command line tool |
| `better_erc_app` | the egui desktop app, binary `better_erc` |
| `better_erc_review` | the footprint review app, binary `berc-footprints`: a footprint drawn over its datasheet, with its 3D model |
| `better_erc_cxx` | the C++ bridge that the KiCad fork's schematic editor calls |
| `erc_book` | writes the book's check pages |
| `erc_fake_mx3` | a fake mx3 backend for the tests of the mx3 part source |
| `erc_cases`, `generate_netlists` | the test schematics as test cases, and their export (in `test_schematics/`) |

The dependency chain is `erc_model`, then `erc_kicad`, then `erc_import`, `erc_analysis` and `erc_checks`. The importer trait lives in the model, so `erc_kicad` stands alone, and each importer is a cargo feature of `erc_import`.

## The test schematics

The test schematics in `test_schematics/sources` are the specification of the checks. Each is a small KiCad sheet named after the check it is for, `<id>_<slug>.kicad_sch` (`i2c-7_segments.kicad_sch`). It holds failing cases next to correct ones that must not fire.

Beside each schematic is a sidecar `<id>_<slug>.expect.toml` with every finding the engine must report on it:

```toml
[[finding]]
check = "BOM-6"
subjects = ["part R3"]
also = ["BOM-5"]          # optional
confidence = "estimate"   # optional, "certain" by default

[[finding]]
check = "SHORT-6"
subjects = ["net +3V3", "pin U1.21"]
cause = "WIRE-5"          # optional, the check whose finding it is folded under

[[not_run]]                # written by hand, only where a check page says so
check = "LAY-1"
need = "layout"
```

A schematic can have other sidecars too: a `.parts.lock.toml` parts snapshot, a `.theme.json` KiCad colour theme, and a `.settings` file of `KEY=VALUE` lines as `--set` takes them. A case that needs a KiCad project of its own lives in a directory `<id>_<slug>/`.

### What the spec test compares

`test_schematics/cases/tests/schematics.rs` imports each schematic, runs every registered check and compares the result with the sidecar:

- The findings must match exactly, in both directions.
- The `[[not_run]]` entries are a subset: each must be reported as not run with its need, while other checks not running is fine. Every check runs on every schematic, so listing them all would make each new check rewrite every sidecar.
- `DRAW` findings are compared on the `draw-*` schematics only, since the others were drawn for their circuit, not for style.

The test also fails on a schematic without a sidecar (or the other way round), on a name that does not start with a catalogue id, and on a registered check that no schematic shows firing.

To accept what the engine now finds, run the test with `BLESS=1` and review the diff:

```sh
BLESS=1 cargo test -p erc_cases --test schematics
```

`BLESS=1` rewrites the findings and keeps the `[[not_run]]` blocks as they are; it never adds any.

The analyses have test schematics of their own in `test_schematics/analyses` (`power`, `parts` with a KiCad 10 variant, `drawing` with a sub-sheet), each with an `.expect.toml` of what the analyses find, one line per fact. They are run by `erc_analysis/tests/analyses.rs`, and `BLESS=1` rewrites them too.

`just check` runs `berc check` on all test schematics against the committed baseline, since they have findings on purpose. `just netlists` exports the pictures that the check pages show.

## Comparing two versions on real designs

A change to a check or an analysis can alter findings on designs that no test schematic resembles. `berc checks compare` runs two berc versions on the same designs and lists the findings that are gone and those that were added. Keep a copy of the binary from before the change, then name it with `--against`:

```console
$ berc checks compare --against ~/old/berc hw/sensor hw/motor
old: berc 0.12.0 (a96fb016, commit 23 Dec 2026 01:10 UTC)
new: berc 0.13.0 (dd9f3646, commit 23 Dec 2026 03:20 UTC)

hw/sensor: 1 gone, 1 added, 14 same
  gone   warning     I2C-9     I2C bus /I2C: pull-up R301 1 kΩ, R302 1 kΩ outside 2.2 kΩ..10 kΩ
  added  warning     BOM-5     R7 has no value
hw/motor: 0 gone, 0 added, 31 same

check      gone  added  designs
BOM-5         0      1        1
I2C-9         1      0        1

2 designs compared, 0 not: 1 findings gone, 1 added
```

Findings match by board and fingerprint, as they do with `berc check --baseline`, so a finding whose message or severity alone changed counts as the same. Waived findings are compared like the others. The candidates of the judgement checks are not compared.

Each version reads the design's project file and its parts snapshot itself. `--only I2C,BOM-5` limits the comparison to some checks and categories; every check still runs, because one check can take over the finding of another. `--variant` checks a variant, and `--jobs` sets how many designs are checked at a time, 4 by default.

The exit code is 0 when the findings are the same on every design, and 1 when any is gone or added. It is 2 for a usage error or when one of the versions could not check a design; the other designs are still compared.

`--format json` gives the comparison to a script:

```json
{
  "schema": 1,
  "old": "berc 0.12.0 (a96fb016, commit 23 Dec 2026 01:10 UTC)",
  "new": "berc 0.13.0 (dd9f3646, commit 23 Dec 2026 03:20 UTC)",
  "checks": [
    { "check": "BOM-5", "gone": 0, "added": 1, "designs": 1 }
  ],
  "designs": [
    {
      "path": "hw/sensor",
      "same": 14,
      "gone": [],
      "added": [
        { "check": "BOM-5", "severity": "warning", "board": "sensor",
          "fingerprint": "BOM-5:part R7", "message": "R7 has no value" }
      ]
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `old`, `new` | the `--version` line of the binary named with `--against`, and of the one that runs the comparison |
| `checks[]` | each check with a finding gone or added: the counts, and the number of designs they are on |
| `designs[].same` | the number of findings both versions have |
| `designs[].gone`, `designs[].added` | the findings only the old version has, and those only the new one has |
| `designs[].error` | why a design was not compared, starting with `old:` or `new:` for the version that failed. Absent when it was compared |

`schema` changes when a field changes meaning or goes away. In Rust, `better_erc::diff::findings` holds the comparison.

## The differential test against KiCad

The KiCad reader is tested against kicad-cli: `erc_kicad/tests/differential.rs` compares its connectivity with KiCad's own netlist of the same schematic, net by net. It runs on the reader's fixtures, on the test schematics and, where `~/git/hw` (or `BERC_HW_DIR`) exists, on a sample of real boards. Where KiCad is not installed the test is skipped with a message. [The board model](model.md#the-differential-test-against-kicad) has the details.

## Adding a check

A check is one Rust file with its catalogue entry, its page and its test schematic. The steps:

1. **Catalogue line and page.** Add the check's line to [checks.md](checks.md), with the next free number of its category. Write its page `docs/checks/<category>/<id>.md` by copying a sibling page: keep its `<!-- berc:... -->` marker lines, which `just book` fills, and write the `**Looks at.**` paragraph, which the not-run hint quotes.
2. **The code.** Write `erc_checks/src/<category>/<id>.rs` (`i2c/i2c_10.rs`) and add the module to the category's `mod.rs`. The file holds a `static META: CheckMeta`, an `impl Check` and a registration; see the example below.
3. **Missing analyses.** A missing analysis goes into `erc_analysis` with its test, a lazy accessor on `Ctx` and, when it is new data, a `Need` with its availability. A missing accessor of the model goes into `erc_model` with its test.
4. **Test schematic.** Draw `test_schematics/sources/<id>_<slug>.kicad_sch` with the failing and the correct case. Run the spec test with `BLESS=1` to write its `.expect.toml`, and add a `[[not_run]]` block by hand only where the page says the check must not run without a need.
5. **Other schematics.** A new check usually fires on other test schematics too: review those new findings in the `BLESS=1` diff.
6. **Pictures and page.** Run `just netlists` for the schematic's pictures and `just book` for the page's generated parts.
7. **Records.** Add the check's file to `features/`, run `spl features index`, and add a line to CHANGELOG.md.

A complete check, `I2C-10`, which reports SCL and SDA pull-ups of different values:

```rust
//! `I2C-10` SCL and SDA pull-ups of different value

use super::{lines, ohms, shown};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c10;

static META: CheckMeta = CheckMeta {
    id: "I2C-10",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[],
};

impl Check for I2c10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for bus in &cx.i2c().buses {
            let Some(pu) = bus.pull_up else { continue };
            let (scl, sda) = (ohms(cx, pu.scl), ohms(cx, pu.sda));
            let (Some(a), Some(c)) = (scl.value, sda.value) else {
                continue;
            };
            if a == c {
                continue;
            }
            let mut f = cx
                .finding(&META)
                .nets(lines(bus))
                .parts([pu.scl, pu.sda])
                .message(format!(
                    "I2C bus {}: SCL pull-up {} is {}, SDA pull-up {} is {}",
                    bus.name,
                    b.part(pu.scl).designator,
                    shown(&scl),
                    b.part(pu.sda).designator,
                    shown(&sda)
                ));
            for (p, v) in [(pu.scl, &scl), (pu.sda, &sda)] {
                if let Some(src) = &v.source {
                    f = f.fact(&b.part(p).designator, shown(v), src.clone());
                }
            }
            out.push(f.fix("the same value on both lines").build());
        }
        out
    }
}

inventory::submit!(Registered(&I2c10));

#[cfg(test)]
mod tests {
    #[test]
    fn different_values() {
        assert_eq!(
            crate::testing::fingerprints(&super::I2c10, "i2c-10_non_equal_pull_ups"),
            ["I2C-10:net /SCL|net /SDA|part R601|part R602"]
        );
    }
}
```

The `CheckMeta` must match the catalogue line: the catalogue test fails when the id, category, severity or tier differ. `needs` decides when the check runs, and `params` declares its [thresholds](engine.md#thresholds-and-settings). The unit test runs the check on its test schematic and compares fingerprints. A check that judges values also names its [inputs](engine.md#input-hashes-keeping-waivers-honest).

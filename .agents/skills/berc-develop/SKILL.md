---
name: berc-develop
description: Use when changing better_erc's own code in this repo, above all adding or changing a check (catalogue, page, erc_checks file, test schematic, BLESS, book); also for analyses, the KiCad reader, importers and signal levels. Not for running berc on a board.
---
# Developing better_erc

Read `CLAUDE.md` first: commands, features/ and CHANGELOG.md rules, check catalogue location. Background: `docs/development.md`, `docs/engine.md`, `docs/model.md`.

## The workspace

Core chain: `erc_model` (board model, facts with provenance, values, importer trait), `erc_kicad` (KiCad 8/9/10 reader), then `erc_import` (Altium, OrCAD, PnP, Smart PDF), `erc_analysis` (part classes, values, rails, I2C, pulls, names), `erc_checks` (engine, one file per check, embedded catalogue, reports). `better_erc` re-exports core; `berc` = CLI, `better_erc_app` = egui app, `better_erc_cxx` = bridge KiCad fork calls. Also `erc_calc` (calculations: figures of circuits with tolerances, one file each, tested on `test_support::Bench`), `erc_parts` (parts snapshot), `erc_step` (STEP reader), `draw_check` (drawing geometry, text boxes, pair sweep and line-up behind DRAW-7/9/34/36/45; no better_erc types), `erc_levels` (signal levels), `erc_book` (writes book's check pages), `erc_fake_mx3`, `test_schematics/` (`erc_cases`, `generate_netlists`).

## Commands

```sh
just test            # cargo test --workspace, then erc_parts and berc with the mx3 feature
just test --changed  # only crates changed against main and their dependents
just test-full       # with every ~/git/hw board in the KiCad differential: CI and before landing
just lint            # clippy -D warnings (also with mx3), fmt --check, erc_book --check
just fmt
just check           # berc check on the test schematics against test_schematics/berc-baseline.json
just check-baseline  # rewrite that baseline after the checks change
just netlists        # kicad-cli export of test schematics to netlists and light/dark SVGs (cached)
just book            # regenerate the check pages' generated parts and the checks nav (committed)
just docs            # serve the book at http://localhost:8000; just docs-build builds it strict
just jobs=4 test     # cap parallelism
```

## Add a check

1. Catalogue line and page. Add line to `docs/checks.md` with next free number of its category (IDs never renumbered or reused). Write `docs/checks/<cat>/<id>.md` by copying sibling page. Keep its `<!-- berc:... -->` marker lines; `just book` fills them. Write `**Looks at.**` paragraph: not-run hint quotes it, catalogue test requires it.
2. Code. Add `erc_checks/src/<cat>/<cat>_<n>.rs` (e.g. `i2c/i2c_10.rs`) and its module in category's `mod.rs`. File holds `static META: CheckMeta`, `impl Check` and `inventory::submit!(Registered(&...))`. Copy shape of `erc_checks/src/i2c/i2c_10.rs` or example in `docs/development.md`.
3. `CheckMeta` must match catalogue line (id, category, severity, tier), else `erc_checks/tests/catalogue.rs` fails. `needs` decides when it runs. `overlaps` must match a `≈` in catalogue. `params` declares thresholds; read with `cx.param(&META, "name")`.
4. Missing data. New analysis goes in `erc_analysis` with its test and lazy accessor on `Ctx`; new kinds of data get a `Need` with its availability. Missing model accessor goes in `erc_model` with its test.
5. Test schematic. Draw `test_schematics/sources/<id>_<slug>.kicad_sch` (lowercase id, e.g. `i2c-10_non_equal_pull_ups.kicad_sch`) with failing cases beside correct ones that must not fire. Optional sidecars: `.parts.lock.toml`, `.theme.json`, `.settings` (`KEY=VALUE` lines). Case needing own project lives in directory `<id>_<slug>/`.
6. Expectations. Run `BLESS=1 cargo test -p erc_cases --test schematics` to write `<id>_<slug>.expect.toml`, then review diff, including new findings on other schematics. Add `[[not_run]]` blocks by hand only where page says check must not run without a need; BLESS never adds them.
7. Unit test in check file: `crate::testing::fingerprints(&super::X, "<id>_<slug>")` against expected fingerprints.
8. Pictures and page: `just netlists`, then `just book`.
9. Records: the check's file `features/<cat>/<ID>-<slug>.md` (copy a sibling), then `spl features index`; one CHANGELOG.md line under `[Unreleased]`. If findings on test schematics changed, `just check-baseline`.
10. Verify: `just test`, `just lint`, `just check`.

## Writing a finding

```rust
cx.finding(&META)
    .nets(...).parts([a, b])                 // subjects: they form the fingerprint
    .message(format!("..."))                 // what is wrong on this design, with values
    .fact("R601", shown(&v), src.clone())    // each value the verdict rests on, with its source
    .input("C4.Vworking", vworking)          // value-judging checks: every verdict input, only those
    .fix("the same value on both lines")
    .build()
```

- Read part values through model and analyses (`cx.values()`, `Part::value`), never tool field by name.
- Read what is fitted through `cx.view()`, so variants and DNP apply.
- Name every input verdict depends on, nothing else; extra input makes waivers go stale for nothing.
- Mark guesses: fact with `Provenance::Assumed` makes finding an `estimate`. Judgement checks report `candidate`s.
- Common accessors: `cx.view()`, `cx.classes()`, `cx.values()`, `cx.power()`, `cx.feeds()`, `cx.i2c()`, `cx.drawing()`, `cx.scenes()`, `cx.derating()`. Plain-function analyses: `package`, `access`, `supply`, `pull`, `analog`, `connector`, `interface`, `pin_name`, `names`.

## What the spec test enforces

`test_schematics/cases/tests/schematics.rs` runs every check on every test schematic. Findings must match sidecar exactly, both directions; `[[not_run]]` entries are subset; DRAW findings compared only on `draw-*` schematics. Also fails on schematic without sidecar, name not starting with catalogue id, registered check no schematic shows firing. Check counts as done in catalogue only when test schematic proves it.

## Compare findings with an older berc

After changing a check or an analysis, compare on real designs; tests do not show side effects there:

```sh
berc checks compare --against ~/old/berc hw/*/*.kicad_pro                # gone and added per design, counts per check
berc checks compare --against ~/old/berc hw/a hw/b --only I2C --format json
```

Matches by board and fingerprint. Exit 0 same, 1 differs, 2 usage error or design not checked. `berc parts list DESIGNS... --format json` gives classes, MPNs and pin uses to try a rule on before writing it. Details: `docs/development.md`.

## Other areas

For KiCad reader, importers, analyses, signal levels or book, read [references/other-areas.md](references/other-areas.md).

## Commits

Work commits use Conventional Commits with crate or category scope and FEATURES or check ID, as in `feat(usb): flag UCPD dead-battery straps against port role (USB-20)` or `test(erc_kicad): add goldens for ...`. One CHANGELOG entry per work commit. Never touch version: `tpm land` writes it.

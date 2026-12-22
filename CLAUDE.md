# CLAUDE.md

Feature tracker: [features/](features), one file per feature, `features/<area>/<ID>-<slug>.md`: front matter (`id`, `title`,
`status`, `summary`, `code`, `related`), then what is `Missing:` and other detail. [FEATURES.md](FEATURES.md) is the index
`spl features index` generates: never edit it. Update the feature's file in the commit that changes the code, then
regenerate the index. IDs are never renumbered or reused; a dropped feature gets `status: dropped`. Changes: [CHANGELOG.md](CHANGELOG.md), one entry per work commit,
under `[Unreleased]`; work commits never touch the version, `tpm land` writes it. The check catalogue (IDs like `I2C-3`) lives in
this repo: [docs/checks.md](docs/checks.md), with a condensed [schematic review checklist](docs/review-checklist.md)
alongside it. New checks go there first, then get a file in `features/` when code exists.
Agent skills for using berc and changing this repo live in [.agents/skills](.agents/skills) (`.claude/skills` links there).
Python prototypes live in `proto/`, each a uv project tested with `uv run pytest` inside it; `just test` does not run them.

## Commands

```sh
just test              # nextest, then the doctests (erc_kicad's differential test exports the test schematics with kicad-cli first; it compares a sample of the hw boards)
just test-full         # the same with every hw board in the differential (30-50 s more): CI and before landing
just lint              # clippy -D warnings + fmt --check
just fmt               # cargo fmt --all
just run               # start the better_erc app (crate better_erc_app)
just check             # berc check on the test schematics against test_schematics/berc-baseline.json
just netlists          # export test_schematics/sources to netlists and SVGs (cached by content hash)
just book              # the book's check pages and checks nav from erc_book (committed; just lint checks them)
just docs              # serve the book (Zensical through uv); just docs-build builds it strict into site/
just logo              # export assets/logo/logo.typ to SVG and PNG (typst, ImageMagick, Montserrat)
just netlist-fixtures  # re-export the per-KiCad-version netlist fixtures with kicad-cli 8, 9, 10 (podman)
just kicad-fixtures    # re-export erc_kicad's differential-test fixtures with kicad-cli 8, 9, 10 (podman)
just footprint-fixture # place the footprint test's library footprints on a board again with KiCad 10 (podman)
just install           # cargo install the better_erc app and the berc CLI (runs just skills first)
just skills            # link .agents/skills into ~/.agents/skills, ~/.claude/skills and ~/.hermes/skills
just deploy            # this PC up to main: pull --ff-only (refuses on local changes), install, check it is on PATH
```

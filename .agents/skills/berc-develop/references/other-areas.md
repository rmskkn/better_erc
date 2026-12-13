# Other areas of the code

Read only for area you touch.

## KiCad reader (`erc_kicad`)

- `erc_kicad/tests/differential.rs` compares connectivity with kicad-cli netlist net by net: committed KiCad 8/9/10 fixture netlists, test schematics through installed kicad-cli, every project under `~/git/hw` (or `BERC_HW_DIR`). `just test` samples 6 boards, `just test-full` (`BERC_HW_FULL=1`) all; `BERC_DIFF_KICAD=8,9,10` adds older versions through podman.
- Canonical dumps in `erc_kicad/tests/golden` rewrite with `BLESS=1`.
- Debug: `cargo run -p erc_kicad --example dump -- FILE` and `cargo run -p erc_kicad --example differential -- board.kicad_sch board.net [8|9|10]`.
- Follow KiCad 10 behaviour; no copying older releases' bugs. Record known old-release difference in test with its release and bug.
- Re-export fixtures: `just kicad-fixtures` or `just netlist-fixtures` (podman).

## Importers (`erc_import`)

- One `Importer` trait (in `erc_model`); each importer = cargo feature of `erc_import`.
- Unknown input becomes note, never panic or failed file. Altium and OrCAD use pest grammars in `erc_import/grammar`.
- `erc_import/tests` import every fixture against committed dump and notes (`BLESS=1`), feed truncated and garbled copies to every importer.
- Smart PDF importer treats PDFs as untrusted: bounded walks, scripts read as text, never run. See `docs/importers.md`.

## Analyses (`erc_analysis`)

- Test schematics in `test_schematics/analyses` with `.expect.toml`, one line per fact, run by `erc_analysis/tests/analyses.rs`; `BLESS=1` rewrites them.
- Every derived fact carries `Provenance::Derived { rule }`, or `Assumed` for guess.

## Signal levels (`erc_levels`)

- Data: `erc_levels/data/signal_levels.toml`. Read each number from its document, give `loc` (PDF page numbers), set `verified = true` only for values read there.
- Validate: `cargo run -p erc_levels --example validate`, or `-- fragment.toml` for fragment. See `docs/signal-levels.md`.

## The book

- `docs/` built by Zensical (`zensical.toml`). Never hand-edit generated blocks between `berc:` markers or checks nav; run `just book`. `just lint` fails when stale.

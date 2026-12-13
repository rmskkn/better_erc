---
name: berc-parts-footprints
description: Use when a better_erc check needs parts.lock.toml, when refreshing it from a part source or mx3, syncing Voltage/Power/Dielectric/Package fields, fixing mx3 datasheet links, or running footprint review with `berc fp`.
---
# Parts snapshot and footprint review

Rating, MPN, footprint checks read part facts from one committed file beside project, `parts.lock.toml`, like Cargo reads `Cargo.lock`. Check run never asks server. No snapshot: those checks report "not run" with need `parts-lock`.

## The parts snapshot

```sh
berc parts refresh --from parts.toml          # project = current dir; or: berc parts refresh hw/board --from parts.toml
berc parts refresh                            # mx3 build only: ask the mx3 part store
berc parts refresh --check --from parts.toml  # CI: write nothing, exit 1 when out of date
```

- Holds every MPN field (`Mpn1`, `MPN_2`, `Manufacturer_Part_Number`, ...) of parts fitted in base design or any variant, each fact with value, source, rank, time; with board file, also footprint reviews of each (footprint hash, MPN) pair.
- File sorted, one line per fact, so git diff shows what changed. Hand edits lost on next refresh: change source instead.
- MPN on board missing from snapshot = finding BOM-20 until next refresh.
- `[parts] lock = "data/parts.lock.toml"` in project file moves it (inside project dir only).
- `--from FILE` takes file in snapshot's own shape. Without it, build with cargo feature `mx3` (`just install` build has it) finds store through `MX3_URL`, tpm's `config.toml`, else `http://localhost:3000`, and token through `MX3_TOKEN` or `~/.config/mx3/token`. Never print token.

Facts checks read: `capacitance`, `resistance`, `inductance`, `tolerance`, `rated_voltage`, `power`, `saturation_current`, `dielectric`, `technology`, `case_eia`.

## Fields from the snapshot

```sh
berc fields sync .            # dry run: lists each change
berc fields sync . --write    # edit .kicad_sch in place (KiCad closed)
```

Run `berc parts refresh` first. Writes `Voltage` (capacitors) and `Power` (resistors) as lowest rating over all MPNs, `Dielectric` as worst ceramic code, `Package` as case all MPNs share. Field equal to board default text variable (`DEFAULT_C_VOLTAGE`, `DEFAULT_R_POWER`, ...) removed. Field left alone, with reason, when an MPN lacks the fact or MPNs differ in case. Rounded rating such as `63mW` for 62.5 mW passes within `drawing.fields.rating_rounding_max` (1 %).

## mx3 datasheet links (LIB-30)

```sh
berc fix datasheet-links .            # dry run
berc fix datasheet-links . --write    # refuses while KiCad holds a lock file
```

Rewrites each `mx3:` Datasheet link to name every MPN field of symbol in field order (`mx3:${Mpn1} ${Mpn2}`), and `lib_symbols` copies from library. Fix library first.

## Footprint review

Review says one footprint, by its review hash (`fp1:` + 16 hex), fits parts of one datasheet. Covers MPNs alone or as family (decoding scheme plus shared package segments, e.g. every Yageo RC0603). Reviews live in part source (`--from FILE` or mx3), never on symbols or footprints. `berc parts refresh` copies them into snapshot.

Loop:

```sh
berc fp todo                                   # what to review, in order: changed, other version, uncovered; then what to fix first
# compare footprint and datasheet: the app's Footprint review tab (better_erc), see docs/footprint-review-app.md
berc fp accept . U4 --from parts.toml --doc RC_Series@rev12 --page 4 --by "Jane Doe" --dry-run
berc fp accept . U4 --from parts.toml --doc RC_Series@rev12 --page 4 --by "Jane Doe"
berc fp check                                  # exit 0 only when every footprint passes: gate CI with it
```

- `berc fp hash Lib.pretty/X.kicad_mod` or `berc fp hash board.kicad_pcb U1` prints hash. Covers pads, footprint clearance/mask/paste, and copper, mask, paste, courtyard, Edge.Cuts graphics; silk, fab, texts, 3D models don't count.
- `berc fp accept` options: `--mpn`, `--family-of` (replace default cover), `--hash ... --footprint-id LIB:NAME` (review library footprint before any board), `--footprint LIB:NAME` (also set symbol's Footprint field in library and every sheet copy).
- `berc fp check --lib Lib.kicad_sym --footprints Lib.pretty --from parts.toml` checks symbol library. `--allow 'VHRD_*'` limits allowed library nicknames.
- `--symbols DIR` / `--footprints DIR` add libraries on PC without KiCad's tables.
- `berc fp model Lib.pretty SOT-23-5` measures STEP models against footprint (LIB-22 to LIB-28).
- Review never edited or deleted, only retracted.

Statuses that fail `berc fp check`: changed (review footprint again), other version, not in lock (run `berc parts refresh`), partial, uncovered, no MPN, no symbol. ok, not fitted, board-only pass.

Rules for agents: do not record review user did not perform. `berc fp accept` states that a person compared footprint with datasheet; run only on user's word, with their name in `--by`.

## Where to read more

- `docs/parts.md`, `docs/footprint-review.md`, `docs/footprint-review-app.md`

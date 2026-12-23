---
name: berc-check-design
description: Use when running `berc check` on a design, reading its findings, enabling "not run" checks, tuning the berc.toml project file, waiving findings, linking boards, or setting up CI with a baseline. Not for drawing style (berc-schematic-drawing) or parts.lock.toml (berc-parts-footprints).
---
# Checking a design with berc

`berc check` reads design itself (KiCad 8, 9, 10 need no KiCad install), runs every implemented catalogue check. Check lacking data never guesses: lands under "Not run" with step that enables it. Book: https://berc.vhrd.tech, built from `docs/` in this repo.

## Run it

```sh
berc check hw/board                  # dir with one design, a .kicad_pro, root .kicad_sch, netlist, EDIF, pstxnet, PnP or Smart PDF
berc check                           # the design in the current directory
berc check hw/board --only I2C,BOM-5 # categories and check IDs; '#k3f' keeps one finding
berc check hw/board --no-merge       # every finding in full (text shows findings that say the same as one block)
berc check hw/board --variant V      # a KiCad 10 variant, DNP flags and field overrides applied
berc check hw/board --format json    # also sarif, md; JSON and SARIF always list every finding
berc explain I2C-9                   # what a check catches, why, how to fix
berc checks list --project hw/board --status not-run   # also: ran, planned; --tier easy|mid|hard|judgement
```

`berc explain` prints page without generated parts. For check's settings and defaults, read `docs/checks/<cat>/<id>.md` (section "Settings") or same page in book.

## Read a finding

```text
  warning    I2C-9 #ttq     I2C bus /I2C: pull-up R301 1 kΩ, R302 1 kΩ outside 2.2 kΩ..10 kΩ
                            net /SCL, net /SDA, part R301, part R302
                            R301 = 1 kΩ (sch board.kicad_sch)
                            window = 2.2 kΩ..10 kΩ (derived I2C-9 default)
                            fix: pick a value inside the window ...
```

Severity, check ID, finding id, message, subjects, facts with source, fix. Keep apart:

- Finding id (`#ttq`) names finding in one run only. Use right away for `--only` or `berc waive`; never store.
- Fingerprint (check ID plus sorted subject names, in JSON report) is durable. Waivers and baselines key on it. Moving parts keeps it; renaming subject changes it.
- `confidence`: `estimate` = one fact assumed (part class from designator prefix, position-bound PDF property). `candidate` = list for person or LLM to judge, never fails run.
- `(also RAIL-1)` = overlapping check's finding on same subjects folded in.
- `leads to error RAIL-9 #326: ...` under a finding = consequence. Fix the cause first. `(warning by itself)` = severity raised by a consequence. JSON: `folded_into`, `own_severity`.

Exit codes: 0 clean, 1 findings at or above `--fail-on` (default `error`; with `--baseline`, new ones only), 2 usage or import error, 3 a `--require`d need missing (wins over 1).

## Get a "not run" check to run

Each not-run line names need and hint. Usual fixes:

| Need | Give it |
|---|---|
| `rail-voltages` | `[nets."NAME"] voltage = 3.3` (or `{ min, max, nominal }`) in project file, or name rail `+3V3_LDO` style |
| `parts-lock` | `berc parts refresh` writes `parts.lock.toml`; see berc-parts-footprints skill |
| `project:KEY` | `--set KEY=VALUE` for one run, or key in project file (`drawing.notes = "../doc/notes.md"`) |
| `layout` | check project with its `.kicad_pcb` beside it |
| `colour-theme` | `--theme vhrd.json` (repeatable) |
| `drawing`, `geometry` | only KiCad schematics have them; netlist or PDF never will |

`pin-roles`, `pin-thresholds`, `pin-functions`, `power-states`, `conduction` and `part-db` never available yet. Checks needing them stay not run; cover by hand with `docs/review-checklist.md`.

## Tune with the project file

Project file is `<name>.berc.toml` beside `<name>.kicad_pro` (or `.kicad_sch`/netlist name without extension), else `berc.toml` in that directory. Commit with design. `--set NAME=VALUE` wins over it for one run.

```toml
[nets."+3V3"]
voltage = 3.3
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }

[derating]                       # factors 1..10; defaults in docs/project-file.md
ceramic_capacitor_v = 2.0

[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }
[checks."I2C-9"]
min_pull_up = 1000

[report]
units = "mil"                    # mm (default), mil, in
```

Other tables: `[drawing]` and `[grounds]` (shared settings, see berc-schematic-drawing), `[parts]` (snapshot path, pin roles by reference), `[internals]` (pinouts, modules, linked boards), `[[waiver]]`. Bad value stops run with exit 2 and names key; unknown key only warns in notes.

Prefer giving design missing data over disabling check. Disable or re-grade check only when user asks or design states why.

## Waive a finding

```sh
berc waive hw/board '#ttq' --reason "Fast-mode Plus bus, 1 kΩ by design" --expires 2027-06-30
berc waive hw/board I2C-1 R5                       # check ID plus subjects that pick one finding
berc waive hw/board 'I2C-1:net /SDA|part R5'       # full fingerprint
```

Appends `[[waiver]]` (fingerprint, who from `git config user.name`, date, reason, optional `input_hash`, `expires`, `board`), creates project file if needed. Several matches refused unless `--all`. Waived finding stays in report as `[waived]`, stops failing run.

Rules for agents:

- Fix design first. Waive only what holds on this design, with reason user gave or agreed to. Never invent reason.
- Waiver with `input_hash` goes stale when any judged value changes (rail voltage, rating, derating). Report then says "is stale, the finding stands". Re-judge it; do not just re-waive.
- Waiver matching nothing shows as note. Remove it.

## CI and baselines

```sh
berc check hw/board --format json > hw/board/berc-baseline.json   # adopt: record today's findings, commit
berc check hw/board --baseline hw/board/berc-baseline.json        # only new findings fail
berc check hw/board --format sarif > berc.sarif                   # GitHub code scanning, run from repo root
berc check hw/board --format md >> "$GITHUB_STEP_SUMMARY"
berc check hw/board --fail-on warning --require layout
```

Full GitHub Actions job in `docs/ci.md`. In this repo, `just check` runs test schematics against `test_schematics/berc-baseline.json`; `just check-baseline` rewrites it.

## Connectors, modules and linked boards

For pin roles of headers and dev boards (`Internals` field), linking second board, mate families, flat cables or fixture needles, read [references/linked-boards.md](references/linked-boards.md).

## Where to read more

- `docs/start.md`: first run, report layout, merging
- `docs/project-file.md`, `docs/waivers.md`, `docs/ci.md`, `docs/part-internals.md`
- `docs/checks.md`: catalogue; `docs/review-checklist.md`: manual pass for what does not run

# Checks in CI

Run `berc check` in a CI job and every push of a board gets the same review. This page shows a working GitHub Actions job first, then explains the parts you can change: when the job fails, how to adopt better_erc on a board that already has findings, and which output format goes where.

## A GitHub Actions job

This job installs `berc`, fails on errors, shows the findings in GitHub code scanning on the schematic files, and puts a Markdown summary on the run page:

```yaml
name: schematic checks
on: [push, pull_request]
jobs:
  berc:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write # upload SARIF to code scanning
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo install --locked --git https://github.com/romixlab/better_erc berc
      - name: berc check
        run: berc check hw/board --format sarif > berc.sarif
      - name: Summary
        if: always()
        run: berc check hw/board --format md >> "$GITHUB_STEP_SUMMARY" || true
      - name: Upload to code scanning
        if: always()
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: berc.sarif
          category: better_erc
```

Run it from the repository root with a relative project path. The SARIF file names the schematic files relative to the current directory, which is what code scanning expects.

## When the job fails

`berc check` exits with 1 when a finding is at or above the `--fail-on` severity, `error` by default. To fail on warnings too:

```sh
berc check hw/board --fail-on warning
```

When stdout is not a terminal (an agent, a CI log), a text report with open findings ends with a short note: every finding is work to fix, warnings, suggestions and the drawing checks (`DRAW`, `WIRE`, `NAME`) included; waive only what is right as it is, and never pass by a baseline, a raised threshold or a check turned off. JSON, SARIF and Markdown carry no note.

A waived finding never fails the run; see [Waivers](waivers.md). The exit codes:

| Code | Meaning |
|---|---|
| 0 | no finding at or above `--fail-on` |
| 1 | findings at or above `--fail-on`; with `--baseline`, only new ones count |
| 2 | usage or import error: no such path, several designs in the directory, an unreadable file, an unknown variant or check, a baseline of another schema |
| 3 | a `--require`d need is not available on a board; wins over 1 |

## Adopt better_erc on a board with findings

A board that already has findings would fail the job from the first day. A baseline fixes that: it records today's findings, and from then on only new ones fail.

1. Write the baseline and commit it:

    ```sh
    berc check hw/board --format json > hw/board/berc-baseline.json
    ```

2. Pass it to every run:

    ```sh
    berc check hw/board --baseline hw/board/berc-baseline.json
    ```

The report then marks each finding new or unchanged, and lists the baseline's findings that are gone as fixed:

```text
0 errors, 1 warning, 0 suggestions, 0 info, 0 candidates · baseline: 0 new, 1 unchanged, 0 fixed · checks: 8 ran, 0 not run, 458 planned · 0 ms
```

Findings are matched by board and fingerprint: the check ID and the names of the nets and parts involved. Moving parts or redrawing a sheet keeps a finding unchanged; renaming its subjects makes it new.

## Require the data a check needs

A check that lacks data does not run, and by default that does not fail the job. When a board must always be checked with its layout, say so:

```console
$ berc check hw/board --require layout
berc: error: required layout not available on board: no layout: import the project with its .kicad_pcb
```

The exit code is then 3. `--require` takes need names, repeated or comma-separated:

| Need | Data |
|---|---|
| `graph`, `part-classes`, `values`, `variant` | the netlist, what kind each part is, part values, what is fitted |
| `rails`, `rail-voltages` | which nets are rails and grounds, and their voltages |
| `layout`, `drawing`, `geometry`, `colour-theme` | the board file, the schematic's labels and flags, its drawn geometry, a colour theme |
| `ecad-project` | the KiCad project file: rule severities and exclusions |
| `parts-lock`, `part-db` | the [parts snapshot](parts.md), a part database |
| `libraries` | the KiCad libraries and 3D model files of the PC, read with `libraries.read = "yes"` ([shared settings](project-file.md#shared-settings)) |
| `multi-board` | boards joined through connectors |
| `project:KEY` | a project setting a check needs, such as `project:drawing.notes` |

`pin-roles`, `pin-thresholds`, `pin-functions`, `conduction`, `passive-roles`, `passive-tech` and `power-states` name what better_erc works out from pin names, part data and the parts between two nets.

## Output formats

| `--format` | Use it for |
|---|---|
| `text` (default) | a terminal; findings worst first, then the checks that did not run and the notes |
| `json` | scripts and baselines: the report with a versioned schema |
| `sarif` | GitHub code scanning: SARIF 2.1.0 |
| `md` | a pull request comment or a job summary |

In SARIF, each catalogue check is one rule, and each finding is a result located at the schematic file and the line of its symbol, or at the file alone where no line is known. Severities map as error to `error`, warning to `warning` and suggestion to `note`.

Text and Markdown show findings of one check that say the same as one block or table row, with every finding named in it, and a finding that [follows from another](start.md#when-one-mistake-causes-several-findings) under its cause. JSON and SARIF list every finding by itself, since scripts, baselines and code scanning read them. There a consequence carries `folded_into`, the check, fingerprint and id of its cause, and a finding raised by a consequence carries `own_severity`, what its own check gave it. The counts in `summary` leave the consequences out; `folded` says how many there are.

The exit code judges every finding by its own severity, under a cause or not, and a baseline compares every finding.

The Markdown summary starts with the counts and a table of the findings, and folds the notes into a `<details>` block:

```text
### better_erc: 0 errors, 1 warning, 0 suggestions

**board** (kicad: 1 sheets, 4 parts, 23 nets)

| | Check | Finding | Subjects |
|---|---|---|---|
| ⚠️ | `I2C-9` `#ttq` | I2C bus /I2C: pull-up R301 1 kΩ, R302 1 kΩ outside 2.2 kΩ..10 kΩ<br>Fix: pick a value inside the window for the bus voltage and mode (TI SLVA689) | net /SCL, net /SDA, part R301, part R302 |
```

## Settings for one run

The [project file](project-file.md) holds a board's settings, committed beside it. For a single run, `--set` gives a setting over its default and over the file:

```sh
berc check hw/board --set I2C-9.min_pull_up=1000 --set drawing.notes=../doc/notes.md
```

## Reference: berc check

```sh
berc check [PROJECT] [--variant V] [--only CAT,ID] [--format text|json|sarif|md]
                   [--baseline report.json] [--fail-on error|warning|suggestion] [--require NEED]
                   [--set NAME=VALUE] [--theme THEME.json] [--units mm|mil|in] [--no-related]
                   [--no-merge]
```

| Option | What it does |
|---|---|
| `PROJECT` | the current directory by default; else a directory with one design in it (its `.kicad_pro`), or a design file: `.kicad_pro`, `.kicad_sch`, a KiCad netlist, Altium EDIF, OrCAD pstxnet, a PnP file |
| `--variant V` | check this variant, with its DNP flags and field overrides, instead of the base design |
| `--only CAT,ID` | only these categories and check IDs (`I2C,BOM-5`); a finding id (`#k3f`) keeps only that finding and what follows from it |
| `--format` | `text`, `json`, `sarif` or `md` |
| `--baseline FILE` | a previous JSON report: only new findings fail |
| `--fail-on` | the severity that fails the run: `error` (default), `warning` or `suggestion` |
| `--require NEED` | data that must be there on every board, else exit code 3 |
| `--set NAME=VALUE` | a setting over its default and over the project file, repeatable |
| `--theme FILE` | a KiCad colour theme ([DRAW-42](checks/draw/draw-42.md) judges colours on it), repeatable |
| `--units` | positions and lengths in messages in `mm` (default), `mil` or `in`; over the project file's `[report] units` |
| `--no-related` | leave out the parts and nets a message names besides its subjects (the `related:` line); JSON always has them |
| `--no-merge` | show every finding in full in text and Markdown; by default the findings of one check that say the same are one block |

`--state` is reserved for a named power state and refused until the project file can name one.

In the better_erc repository, `just check` runs `berc check` on the test schematics against the committed `test_schematics/berc-baseline.json`, since they have findings on purpose, and `just check-baseline` rewrites it.

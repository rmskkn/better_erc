# Waivers

Some findings are right in general and wrong for one board: a pull-up that sits on the mating board, a value chosen on purpose outside the usual window. A waiver records that a person looked at such a finding and accepted it, with the reason. The finding stays visible in the report but no longer fails the run.

The first answer to a finding is a better design. A waiver is for what holds on this design only.

## Waive a finding

Every finding in a text report has a finding id, such as `#ttq`. Pass that id to `berc waive` with a reason:

```console
$ berc waive hw/board '#ttq' --reason "Fast-mode Plus bus, 1 kΩ by design" --expires 2027-06-30
waived I2C-9:net /SCL|net /SDA|part R301|part R302 in ./board.berc.toml
```

`berc waive` checks the design first, picks the finding and appends a waiver to the [project file](project-file.md). It creates `<name>.berc.toml` when there is none, and leaves the rest of the file as it is:

```toml
[[waiver]]
fingerprint = "I2C-9:net /SCL|net /SDA|part R301|part R302"
who = "Jane Doe"
date = 2026-11-29
reason = "Fast-mode Plus bus, 1 kΩ by design"
expires = 2027-06-30
```

`who` comes from `git config user.name` unless you pass `--who`. Commit the file with the design, so every run sees the waiver.

## What a waived finding looks like

The next run still shows the finding, marked `[waived]`, with who accepted it and why:

```text
I2C - I2C
  warning    I2C-9 #ttq     I2C bus /I2C: pull-up R301 1 kΩ, R302 1 kΩ outside 2.2 kΩ..10 kΩ [waived]
                            net /SCL, net /SDA, part R301, part R302
                            ...
                            waived by Jane Doe on 2026-11-29: Fast-mode Plus bus, 1 kΩ by design

0 errors, 0 warnings, 0 suggestions, 0 info, 0 candidates, 1 waived · checks: 8 ran, 0 not run, 458 planned · 0 ms
```

A waived finding does not count in the error and warning totals and does not fail the run; the summary counts it as waived. SARIF marks it as an accepted external suppression.

## Waive a finding in the app

Open the finding on the Findings page and choose "Waive…". The form asks for the reason and for who accepts the finding, at first the `user.name` of git. If the waiver should end, type its last day as `2027-06-30`. The "Waive" button writes the same entry to the project file as `berc waive`, and the design is checked again. The button is off until there is a reason, a name, and a valid day, and its hover text says what is missing.

The waived finding leaves the list. "Waived" in the toolbar shows it again, with who accepted it, when, and why. "Remove waiver" takes the entry out of the project file.

When a waiver has expired, or when what the check judged has changed, the open finding says so. "Waive again…" starts with the old reason and replaces the old entry.

In a design with linked boards the waiver names its board.

## Causes and consequences

A finding shown [under its cause](start.md#when-one-mistake-causes-several-findings) has a fingerprint and an id of its own, and is waived like any other. It then stays under its cause and no longer raises the severity.

Waiving the cause does not waive its consequences. They appear as findings of their own, since accepting a rail's name does not accept a regulator without headroom.

## Pick a finding without its id

The finding id is the shortest way to name a finding, but there are two others:

- A check ID with subject names that pick one finding: `berc waive hw/board I2C-1 R5`.
- The full fingerprint, as the JSON report gives it: `berc waive hw/board 'I2C-1:net /SDA|part R5'`.

When several findings match, `berc waive` refuses and lists them. `--all` waives every finding that matches instead. `--variant V` picks the finding in a variant.

## When a waiver stops applying

A waiver is keyed on the finding's fingerprint: the check ID and the sorted names of its subjects. The fingerprint does not change when a sheet is redrawn or parts move, only when the subjects change.

So a waiver could outlive what it judged. A capacitor accepted at 6.3 V on a 3.3 V rail would stay accepted after the rail became 5 V. To prevent that, checks that judge values (ratings, part data against requirements) give their findings an input hash: a hash of every value the verdict rests on, written `in1:` and 16 hex digits. `berc waive` stores it in the waiver.

A waiver with an input hash applies only while the finding's hash is the same. When any input changes, the waiver is stale, the finding counts again, and the report says so:

```text
project board.berc.toml: waiver of RATE-1:part C4 (Jane Doe, 2026-11-25) is stale, the finding stands: its inputs changed (in1:3f0c... then, in1:91aa... now)
```

A waiver also stops applying after its `expires` day. A waiver that matches no finding, because the finding was fixed or its subjects renamed, is listed as a note, so the file can be cleaned up. Only a check that ran can say so: a run with `--only` stays silent about the waivers of the other checks.

## Waivers in the JSON report

The JSON report lists every waiver with what it matched (`waivers`). Each waived finding carries its waiver with a status: `applied`, `stale` or `expired`.

## Reference

### Waiver keys

| Key | Required | Meaning |
|---|---|---|
| `fingerprint` | yes | the finding's fingerprint, as the JSON report gives it |
| `who` | yes | who accepted it |
| `date` | yes | when (`2026-11-25`) |
| `reason` | yes | why it holds on this design |
| `input_hash` | no | the finding's input hash when it was judged |
| `expires` | no | the last day it applies |
| `board` | no | only on this board, for a design with several |

### berc waive

```sh
berc waive PROJECT FINDING [SUBJECT...] --reason TEXT [--who NAME] [--expires DATE] [--variant V] [--all]
```

| Exit code | Meaning |
|---|---|
| 0 | written |
| 1 | no finding matches, it is already waived, or several match without `--all` |
| 2 | usage, import or write error |

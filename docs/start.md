# Getting started

This page takes you from nothing to a first check of your own KiCad project. You install the `berc` command line tool, run it on a design, read what it reports, and tune one check with a project file. It takes about ten minutes.

## Install berc

You need a Rust toolchain, 1.92 or newer, from [rustup](https://rustup.rs). Install the command line tool straight from the repository:

```sh
cargo install --locked --git https://github.com/romixlab/better_erc berc
```

Check that it is on your `PATH`. The version line names the git commit the binary was built from and that commit's time:

```console
$ berc --version
berc 0.6.8 (fbb81da, commit 29 Nov 2026 08:54 UTC)
```

Shell completion offers check IDs, categories and the variants of the design in the current directory. Add one line to your shell's start file:

- bash, in `~/.bashrc`: `source <(COMPLETE=bash berc)`
- zsh, in `~/.zshrc`: `source <(COMPLETE=zsh berc)`
- fish, in `~/.config/fish/config.fish`: `COMPLETE=fish berc | source`

## Check a design

Point `berc check` at a project directory, its `.kicad_pro` or its root `.kicad_sch`. better_erc reads the KiCad files itself, so KiCad does not need to be installed:

```sh
berc check hw/board
```

Without a path, `berc check` checks the design in the current directory.

The report lists the findings worst first, grouped by category. Here is one finding from `board.kicad_sch`, a small test schematic with an I2C bus whose pull-ups are 1 kΩ:

```text
I2C - I2C
  warning    I2C-9 #ttq     I2C bus /I2C: pull-up R301 1 kΩ, R302 1 kΩ outside 2.2 kΩ..10 kΩ
                            net /SCL, net /SDA, part R301, part R302
                            R301 = 1 kΩ (sch board.kicad_sch)
                            R302 = 1 kΩ (sch board.kicad_sch)
                            window = 2.2 kΩ..10 kΩ (derived I2C-9 default)
                            fix: pick a value inside the window for the bus voltage and mode (TI SLVA689)
```

A finding has these parts, top to bottom:

- **Severity and check ID.** `warning` is the severity; `I2C-9` is the check that fired. The ID never changes, so a waiver or a CI rule that names it stays valid.
- **Finding id.** `#ttq` names this one finding in this run. Use it to show only this finding (`--only '#ttq'`) or to waive it.
- **Message.** What is wrong on this design, with the values it found.
- **Subjects.** The nets and parts involved, as KiCad names them.
- **Facts.** The values the verdict rests on and where each came from: the schematic file, or the check's default.
- **Fix.** How to repair it.

## Drawing style comes last

Some checks judge only how the drawing looks, such as text that reads vertically or a sheet that is nearly empty. Their findings appear after all the others, under `Drawing style` with their number, so that they do not mix with findings that can point at a mistake in the circuit. In Markdown the group is folded. They are on by default and count in the last line and the exit code like any other finding.

## When a check fires many times

One check often fires on many parts of a design, such as a missing field on every resistor. To keep such repeats from burying the rest, the report merges them. Of each check and severity, it shows the first three findings in full and folds the rest into one line. That line counts the folded findings and names their parts, or their pins or nets where a finding names no part:

```text
  warning    IO-1 #rpm      U6.3 (CP) on unconnected-(U6-CP-Pad3): nothing drives the net, the input floats
                            net unconnected-(U6-CP-Pad3), pin U6.3
                            fix: a driver, or a pull to the safe level
  ...
  warning    IO-1           2 more of the same: U9.3, U9.5
```

A check with four findings shows all four, since a line for one finding saves nothing. A long list of names ends with a count, such as `and 12 others`. When the folded findings name more parts than there are findings, the line says how many parts, as in `3 more of the same (17 parts)`. To see every finding in full, with its finding id, add `--no-merge`. Merging changes only what the text and Markdown reports show. The exit code, the counts in the last line, and the JSON and SARIF reports always include every finding.

## Read the summary line

The last line sums the run up:

```text
1 error, 7 warnings, 11 suggestions, 0 info, 0 candidates · checks: 160 ran, 14 not run, 458 planned · 3 ms
```

When the report merged findings, the line also says how many, as in `· 86 merged (--no-merge shows all)`. The exit code is 1 when any finding is an error, and 0 otherwise. [Checks in CI](ci.md) shows how to change that threshold.

## Learn what a check is about

Every check has a page in this book, and `berc explain` prints it in the terminal:

```console
$ berc explain I2C-9
I2C-9 Pull-up value outside the recommended range

warning · impl: easy

Looks at. Pull-up value.

What it catches. A pull-up below Rp(min) ≈ (VDD − 0.4 V) / 3 mA (≈ 1 kΩ at 3.3 V, 470 Ω at 1.8 V) or above the usual 10 kΩ, or a value that does not parse.
...
```

To list every check with its severity and whether it runs on your design, use `berc checks list --project hw/board`.

## When a check does not run

Some checks need data that a schematic does not hold, such as a rail voltage or a part's rated voltage. Such a check never guesses. The report lists it under **Not run**, with what it needs and how to provide it:

```text
Not run
  RATE-1   needs parts snapshot: no parts snapshot beside the project: `berc parts refresh` writes parts.lock.toml (CFG-9) (the check looks at: rail voltage across the capacitor, its voltage rating (value field or MPN))
  DRAW-50  needs project file: drawing.notes: `drawing.notes` is not set: --set drawing.notes=FILE or the better_erc project file (CFG-2) (the check looks at: the schematic drawing (geometry), the setting `drawing.notes`)
```

The hint names the step that enables the check. Here, `RATE-1` needs the [parts snapshot](parts.md), and `DRAW-50` needs a setting in the [project file](project-file.md).

## Tune a check with a project file

Say the 1 kΩ pull-ups above are deliberate: the bus runs in Fast-mode Plus. Tell better_erc so in a project file. It is a TOML file beside the design, named after it: `board.berc.toml` for `board.kicad_pro` or `board.kicad_sch`.

```toml
[checks."I2C-9"]
min_pull_up = 1000
```

Run the check again, and the finding is gone:

```console
$ berc check board.kicad_sch --only I2C
board (kicad: 1 sheets, 4 parts, 23 nets)

0 errors, 0 warnings, 0 suggestions, 0 info, 0 candidates · checks: 8 ran, 0 not run, 458 planned · 0 ms
```

`--only` takes check IDs and categories, comma-separated (`--only I2C,BOM-5`). The project file also gives net voltages, rating margins and accepted findings; [the project file](project-file.md) covers each of them.

## Check inside KiCad

A fork of KiCad links better_erc into the schematic editor. Its Electrical Rules Checker runs the better_erc checks beside KiCad's own, on the open sheets including unsaved edits, and lists the drawing findings in a group of their own. The fork is the `vhrd/10.0` branch of [romixlab/kicad-source-mirror](https://github.com/romixlab/kicad-source-mirror/tree/vhrd/10.0).

## Install from a clone

From a clone of the repository, `just install` builds and installs the three binaries: `berc`, the desktop app `better_erc` and the footprint review `berc-footprints`. Without [just](https://github.com/casey/just), install them with cargo:

```sh
cargo install --locked --path berc             # the command line tool
cargo install --locked --path better_erc_app   # the desktop app, binary better_erc
cargo install --locked --path better_erc_review   # the footprint review, binary berc-footprints
```

The desktop app opens the designs that the importers read: a `.kicad_pro`, or the folder it is in, is the usual choice. The [footprint review](footprint-review-app.md) is an app of its own, `berc-footprints`. Start it with `better_erc`, with the designs to open as arguments, or with `just run` from the clone.

The default build has no network code. The cargo feature `mx3` adds the mx3 part store as a part source for `berc parts refresh` and `berc fp accept`, through an HTTP client (reqwest with rustls):

```sh
cargo install --locked --path berc --features mx3
```

## Where to go next

- [The project file](project-file.md): net voltages, rating margins and check settings.
- [Waivers](waivers.md): accept a finding that holds on this design.
- [Checks in CI](ci.md): output formats, exit codes and baselines.
- [Readable git diffs](git-diffs.md): `git diff` of KiCad files as readable text.
- [The drawing guide](drawing-guide.md): how to draw a sheet that reads at a glance.

<div class="berc-hero" markdown>
![better_erc](assets/logo/better_erc-light.svg){ .berc-hero--light } ![better_erc](assets/logo/better_erc-dark.svg){ .berc-hero--dark }
</div>

# better_erc { .visually-hidden }

better_erc checks electronics designs, from digital and power to analog and RF, for the mistakes a design review catches. The ERC built into an EDA tool checks pin types: an output driving an output, an input left open. better_erc knows the circuit: an I2C bus without pull-ups, a USB-C receptacle without its CC resistors, a rail that nothing powers, a capacitor rated below its working voltage.

Every check has an ID such as `I2C-1`, made of its category and a number. The ID never changes, so a waiver, a baseline or a CI rule that names it stays valid. Each check has a page in this book with what it catches, why it matters, how to fix it, and a test schematic with the finding better_erc reports on it.

## How a run works

better_erc reads a KiCad project itself: the sheets, the symbols with their fields, the wires and labels, and the board when there is one. From these it builds one board model, finds the rails, the buses and what kind each part is, and runs every check on it. A check that needs data the design does not hold, such as a rail's voltage, never guesses: the report lists it as not run, with what would enable it.

```console
$ berc check hw/board
```

## Where to start

- [Getting started](start.md) installs `berc`, runs the checks on a design and reads the report.
- [The project file](project-file.md) gives rail voltages, rating margins and check settings, and [waivers](waivers.md) accept findings that hold on one design.
- [Checks in CI](ci.md) covers output formats, exit codes and baselines.
- [The drawing guide](drawing-guide.md) explains how to draw a sheet that reads at a glance; the `DRAW` checks automate part of it.
- [The check catalogue](checks.md) lists every check, implemented or planned, by category.

## The rest of the book

- [What better_erc does](features.md): every tool and what works today.
- [Readable git diffs](git-diffs.md): `berc textconv` for KiCad files.
- [The review checklist](review-checklist.md): the catalogue as one review pass over a schematic.
- [Part facts](parts.md), [placing fields](place-fields.md), [footprint review](footprint-review.md) and [reviewing footprints in berc-footprints](footprint-review-app.md): the parts snapshot and the tools built on it.
- [Probe access](probe-access.md): where a hand probe reaches each net of a board.
- [Where a net goes](net-lookup.md): one net or one part, with its pins, the passives behind it, and its rails.
- [The check engine](engine.md), [the board model](model.md), [the importers](importers.md), [signal levels](signal-levels.md), [the part database](part-database.md) and [developing better_erc](development.md): how better_erc works inside, and how to add a check.

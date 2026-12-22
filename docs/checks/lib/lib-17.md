# `LIB-17` Symbol or footprint link out of date

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on TOOL-3 |

**Missing:** footprint filters, graphics, pin styles, fields, alternate pin functions; libraries of linked boards.

**Data it needs:** graph, libraries.

<!-- berc:facts-end -->

**Looks at.** The symbol copy the schematic embeds for each part, the part's `Footprint` field, and the libraries both name, found through the project's and the user's `sym-lib-table` and `fp-lib-table`.

**What it catches.** A symbol in the schematic that is no longer the same as the symbol in its library (the library was fixed, the schematic still has the old copy), or a symbol or footprint link that leads nowhere: the library is in no table, disabled or not on disk, or it has nothing of that name.

**Why it matters.** KiCad embeds a copy of each symbol in the schematic. When a library symbol is corrected (a pin type, a pin number, the `PF2-NRST` name of `LIB-7`), older schematics keep the wrong copy until someone updates them. A broken footprint link means the board was laid out with whatever footprint happened to be loaded, and the next update may swap it.

**Example.** An MCU symbol's pin name is corrected in the library from `PF2` to `PF2-NRST`; any board that placed the old symbol keeps `PF2` until its symbols are updated from the library. ERC reports "Symbol doesn't match copy in library" only when the library is installed on the reviewer's PC.

**How to check.** Find each part's symbol in its library, a derived symbol with the pins of its parent, and compare the pins with the embedded copy: number, name, electrical type, unit, and whether a supply pin is hidden, since KiCad joins a hidden one to the net of its name. What only changes the drawing is not compared: graphics, pin styles, fields, alternate pin functions. Then look for the `.kicad_mod` behind each footprint link. A part without a footprint yet is left alone. There is one finding for each library, symbol or footprint to fix, over all its parts.

The check reads files of the PC it runs on, so it runs only with `libraries.read` set to `yes` ([shared settings](../../project-file.md#shared-settings)), and otherwise reports itself as not run. KiCad's ERC compares the drawing as well ("Symbol doesn't match copy in library") and holds each footprint against the symbol's filters ("Assigned footprint doesn't match footprint filters").

**Fix.** Update symbols from the library (and review the changes), correct the link, or add the library to the project's table.

**References.** KiCad ERC "Miscellaneous ERC checks"; KLC S5.1 (default footprint links to a valid footprint).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."LIB-17"]`, or for one run with `--set LIB-17.NAME=VALUE`. A name that starts with `libraries.` is shared by several checks and is set under that name alone.

| Setting | Default | Meaning |
|---|---|---|
| `libraries.read` | `no` | whether the KiCad libraries and the 3D model files of this PC are read: the result depends on what is installed, and reading the models of a large board takes up to a minute |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only LIB-17` reports on it.

### `lib-17_stale_links`

<div class="berc-sheet" markdown>
![The test schematic lib-17_stale_links](../../assets/schematics/lib-17_stale_links.svg#only-light){ width="1141" }
![The test schematic lib-17_stale_links](../../assets/schematics/lib-17_stale_links-dark.svg#only-dark){ width="1141" }
</div>

```text
  warning    LIB-17 #npt    footprint Fixture:LAND2_Old of R1 is not in its library
                            part R1
                            footprint = Fixture:LAND2_Old (sch lib-17_stale_links.kicad_sch)
                            fix: change the link to what the library calls it now, or put it back in the library
                            input in1:bf0db65db809d9a8
  warning    LIB-17 #dsx    footprint library Elsewhere of R2, R3 is in no fp-lib-table
                            part R2, part R3
                            footprint = Elsewhere (sch lib-17_stale_links.kicad_sch)
                            fix: add the library to the project's library table, or change the link to one that is there
                            input in1:c6a1c36335089962
  warning    LIB-17 #d4r    footprint LAND2 of R4 names no library
                            part R4
                            footprint = LAND2 (sch lib-17_stale_links.kicad_sch)
                            fix: change the link to what the library calls it now, or put it back in the library
                            input in1:116cffc7b343455f
  warning    LIB-17 #f87    symbol Fixture:SENSOR3 of U1, U2 differs from its library: pin 3 is passive IO3, in the library bidirectional IO3-BOOT
                            part U1, part U2
                            related: pin U1.3, pin U2.3
                            symbol = Fixture:SENSOR3 (sch lib-17_stale_links.kicad_sch)
                            fix: update the symbol from the library and review the changes
                            input in1:469aee2c525d1722
  warning    LIB-17 #d0p    symbol Fixture:RENAMED of U5 is not in its library
                            part U5
                            symbol = Fixture:RENAMED (sch lib-17_stale_links.kicad_sch)
                            fix: change the link to what the library calls it now, or put it back in the library
                            input in1:c14fdf7e0944cb38
  warning    LIB-17 #gk4    symbol library Elsewhere of U6 is in no sym-lib-table
                            part U6
                            symbol = Elsewhere (sch lib-17_stale_links.kicad_sch)
                            fix: add the library to the project's library table, or change the link to one that is there
                            input in1:a82d4731bd33b46d
```

LIB-17 also fires on the test schematics of other checks: `lib-22_missing_model`, `lib-23_model_off_courtyard`, `lib-24_bare_pad`, `lib-26_inch_model`.

<!-- berc:generated-end -->

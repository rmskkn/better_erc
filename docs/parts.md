# Part facts

Some checks need to know what a part really is: the voltage rating of the capacitor an MPN orders, the case of a resistor, whether a footprint was reviewed for it. better_erc reads those facts from one file committed beside the project, the parts snapshot `parts.lock.toml`, much as Cargo reads `Cargo.lock`. A check run never asks a server, so CI runs offline and gives the same result on every PC.

You need the snapshot as soon as a board's parts carry MPN fields and you want the rating checks, the BOM checks against MPNs, or [footprint review](footprint-review.md). Without it those checks report themselves as not run.

## Writing the snapshot

`berc parts refresh` writes the snapshot from a part source. Here the source is a hand-filled file, `parts.toml`:

```console
$ berc parts refresh --from parts.toml
./parts.lock.toml: 6 MPNs (0 not found), 6 footprint pairs (4 covered) from file parts.toml: written
```

The project is the current directory unless you name one (`berc parts refresh hw/board --from parts.toml`). A second run with nothing changed in the board or the source writes nothing and says `unchanged`.

Commit `parts.lock.toml` with the board. From then on `berc check` and `berc fp check` read it.

## What the snapshot holds

The snapshot holds every MPN field (`Mpn1`, `MPN_2`, `Manufacturer_Part_Number` and so on) of the parts fitted in the base design or in any variant. For each MPN it keeps the facts the checks use, each with its value, the source that stated it, its rank and when:

```toml
[[part]]
mpn = "A-1"
match = "found"
missing = ["case_eia", "dielectric", "inductance", "power", "resistance", "saturation_current", "technology", "tolerance"]
facts = [
    { key = "capacitance", value = 0.0000001, unit = "F", source = "manual", rank = 100, at = "2026-11-25T00:00:00Z" },
    { key = "rated_voltage", value = 25.0, unit = "V", source = "manual", rank = 100, at = "2026-11-25T00:00:00Z" },
]
```

With a board file, the snapshot also holds the footprint reviews. For the review hash of each board footprint's library footprint and each MPN placed with it, it lists the reviews that cover the pair (the board copy's hash is used where no library file is found). `--symbols` and `--footprints` add libraries to search, as for `berc fp check`.

The file is sorted, with one line per fact. So its git diff after a refresh shows exactly what changed in the source: a new value, a new review, a retracted one. An MPN taken off the board leaves the file. Edits by hand are lost on the next refresh.

## Keeping the snapshot current

An MPN on the board that the snapshot lacks is a finding, [BOM-20](checks/bom/bom-20.md), until the next refresh. A new part cannot reach the BOM unchecked:

```console
$ berc check . --only BOM-20
board (kicad: 1 sheets, 7 parts, 7 nets, layout)

BOM - BOM hygiene
  warning    BOM-20 #r80    MPN A-2 on U1, U5 is not in the parts snapshot: its facts and footprint reviews are not checked
                            part U1, part U5
                            fix: run `berc parts refresh` and commit parts.lock.toml
```

In CI, `--check` writes nothing and exits 1 when the snapshot is out of date:

```console
$ berc parts refresh --check --from parts.toml
./parts.lock.toml: 6 MPNs (1 not found), 6 footprint pairs (3 covered) from file parts.toml: out of date (not written)
```

The project file can put the snapshot elsewhere, inside the project directory: `[parts] lock = "data/parts.lock.toml"` (see [the project file](project-file.md)).

## Where part data comes from

`--from FILE` takes part data from a file in the snapshot's own shape: hand-filled facts, or another board's snapshot.

Without `--from`, a berc built with the `mx3` cargo feature asks the mx3 part store for the facts by MPN (`params/by_mpn`) and the reviews of each pair (`fp/review/check`). It finds the store as the mx3 command line does:

- the URL from `MX3_URL`, else `[share] mx3_url` in tpm's `config.toml` (`TPM_ROOT`, else `~/git/tpm`), else `http://localhost:3000`;
- the token from `MX3_TOKEN`, else `~/.config/mx3/token` (written by `mx3 token set`).

The token is sent only in the request header and is never printed. A default build has no network code; [Getting started](start.md) shows how to build with the feature.

## Writing display fields from the snapshot

A resistor's or capacitor's display fields should state what all its MPNs guarantee. `berc fields sync` writes them from the snapshot. By default it is a dry run that lists each change:

```console
$ berc fields sync .
C2 Voltage: add 25V
C3 Dielectric: remove X7R (the board default)
C5 Voltage: remove 25V (the board default)
C6 Dielectric: remove X5R (the board default)
R3 Power: remove 167mW (the board default)
C4 Voltage: left alone, Mpn1 CL05A104KA5NNNC has no rated_voltage
Dry run: 0 fields set, 1 added, 4 removed in 1 files; 1 left alone; --write edits the files.
```

Run `berc parts refresh` first, since the fields follow the snapshot. Close the schematic in KiCad, then run again with `--write` to edit the `.kicad_sch` files in place; every other byte stays. A run after `--write` finds nothing to do, and the [BOM-12](checks/bom/bom-12.md) findings on these fields are gone.

### What each field states

| Field | Value written |
|---|---|
| `Voltage` (capacitors), `Power` (resistors) | the lowest rating over all MPNs: `25V`; a power below 1 W in whole mW (62.5 mW is `63mW`), or with more digits where that rounds too far (`2.5mW`); 1 W or more as `1W` |
| `Dielectric` (capacitors) | the worst code of the ceramic MPNs, the one every other code covers (`X5R` for `X5R` and `X7R`) |
| `Package` | the case every MPN has (`0402`) |

### Board defaults are taken off the part

A field equal to the board default is removed from the part. The defaults are the text variables `DEFAULT_C_PACKAGE`, `DEFAULT_C_VOLTAGE`, `DEFAULT_C_DIELECTRIC`, `DEFAULT_R_PACKAGE` and `DEFAULT_R_POWER`, which a drawing sheet can show once for the whole board.

A part without the field whose value is off the default gets one, shown and placed as [`berc place-fields`](place-fields.md) places fields; `--set` takes its `drawing.fields.*` settings. Only these four fields change, and nothing else is removed.

### When a field is left alone

A field is left as it is, and listed with the reason, when an MPN lacks the fact (no rated voltage, no `case_eia`), a dielectric code does not read, or the MPNs differ in case. A part with no MPN in the snapshot is not touched.

### Rounded ratings

A `Voltage` or `Power` text states a rating when it equals the rating, or when it is a close rounding: the rating rounded half up to the precision of the text. The two may differ by at most `drawing.fields.rating_rounding_max` percent of the rating, 1 by default; set it with `--set` or in the project file.

So `63mW` states 62.5 mW (1/16 W, 0.8 % apart), while `62mW` and `0.1W` do not. A fraction such as `1/16W` is not rounded. A field that already states the rating keeps its text.

## Reference

### Facts the checks read

| Key | What it holds |
|---|---|
| `capacitance`, `resistance`, `inductance` | the value, in F, Ω, H |
| `tolerance` | below and above the value, in % or in its unit |
| `rated_voltage`, `power`, `saturation_current`, `rated_current` | ratings, in V, W, A, A |
| `dcr` | the DC resistance of an inductor or a ferrite bead, in Ω |
| `dielectric`, `technology`, `case_eia` | words: `X7R`, `thick_film`, `0402` |
| `case` | the package as a distributor names it: `SOT-23-6`, `16-VFQFN Exposed Pad` |
| `lifecycle` | whether the part is still made: `Active`, `Not For New Designs`, `Last Time Buy`, `Obsolete` |

### Commands

| Command | What it takes | Options |
|---|---|---|
| `berc parts refresh [PROJECT]` | a directory with one design, or a design file; default `.` | `--from FILE`, `--symbols DIR`, `--footprints DIR`, `--check`, `--format text` or `json` |
| `berc parts list [PROJECT]...` | directories with one design each, or design files; default `.` | `--variant V`, `--jobs N`, `--format text` or `json`; see [Listing every part](net-lookup.md#listing-every-part) |
| `berc fields sync [PROJECT]` | a directory with one `.kicad_pro`, or the `.kicad_pro`; default `.` | `--write`, `--set NAME=VALUE` |

### Exit codes

| Command | 0 | 1 | 2 |
|---|---|---|---|
| `berc parts refresh` | written or unchanged | out of date (`--check`) | the design, the source or the file failed |
| `berc parts list` | listed | | usage error, or a design could not be read |
| `berc fields sync` | planned or written | | usage, read or write error, or no snapshot |

Both editing commands write nothing when any file fails to edit.
